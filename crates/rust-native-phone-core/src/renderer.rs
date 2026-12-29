use std::{
    cell::{Cell, Ref, RefCell},
    fmt,
};

use crate::{Config, Effect, Element, Node, NodeId, Tree, tree::IdSet, view::Drafts};

/// Creates and changes native views.
///
/// Every method may be called while another one is still running, because native lists ask
/// for rows in the middle of a change. Implementations use interior mutability and keep
/// borrows short.
pub trait Backend {
    /// Capture existing native frames before reconciling a change, if needed for motion.
    fn before_update(&self, _tree: &Tree) {}

    /// Make the native view for an element. Its children come later through
    /// [`set_children`](Self::set_children).
    fn create(&self, id: NodeId, node: &Node, tree: &Tree);

    /// Bring a native view in line with its element, changing only what differs. The native
    /// state may already match, or may have been changed by the user.
    fn update(&self, id: NodeId, node: &Node, tree: &Tree);

    /// Show exactly these children in this order. List rows in `children` may not have
    /// native views yet; ask for them with [`Runtime::mount`](crate::Runtime::mount).
    fn set_children(&self, id: NodeId, node: &Node, tree: &Tree);

    /// Let go of a native view that is no longer described.
    fn remove(&self, id: NodeId);

    /// Everything for this version of the screen has been sent.
    fn commit(&self, tree: &Tree);

    /// Open the keyboard for a text field.
    fn focus(&self, id: NodeId);

    /// Request screen reader focus independently of keyboard focus.
    fn accessibility_focus(&self, _id: NodeId) {}

    /// Bring a descendant of a scroll view or a row in a list into view.
    fn scroll_to(&self, container: NodeId, child: NodeId);

    /// Do something outside the view tree.
    fn perform(&self, effect: Effect);

    /// Start or stop sending foreground positions to [`Runtime::location`](crate::Runtime::location).
    fn watch_location(&self, enabled: bool);

    /// Apply settings for the whole app. Called once before anything else.
    fn configure(&self, config: Config);

    /// The phone's preferred language tag.
    fn language(&self) -> String;
}

/// Keeps native views in line with the tree.
pub struct Renderer<B> {
    backend: B,
    tree: RefCell<Tree>,
    mounted: RefCell<IdSet>,
    last_id: Cell<NodeId>,
}

impl<B> fmt::Debug for Renderer<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("mounted", &self.mounted)
            .finish_non_exhaustive()
    }
}

impl<B: Backend> Renderer<B> {
    /// Start with nothing on screen.
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            tree: RefCell::default(),
            mounted: RefCell::default(),
            last_id: Cell::new(0),
        }
    }

    /// The platform's side.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Everything that is currently described.
    pub fn tree(&self) -> Ref<'_, Tree> {
        self.tree.borrow()
    }

    /// Move to the next version of the screen. `touched` is the element the user just
    /// changed, which is always sent again because its native state may be ahead.
    pub(crate) fn apply(&self, drafts: Drafts, touched: Option<NodeId>) -> Vec<NodeId> {
        let mut last_id = self.last_id.get();
        let (next, ids) = self.tree.borrow().next(drafts.0, &mut last_id);
        self.last_id.set(last_id);
        let old = self.tree.replace(next);
        let tree = self.tree.borrow();

        if self.is_mounted(Tree::ROOT) {
            self.backend.before_update(&tree);
            self.sync(Tree::ROOT, &old, &tree, touched);
        } else {
            self.mount_in(Tree::ROOT, &tree);
        }

        let mut gone: Vec<NodeId> = {
            let mut mounted = self.mounted.borrow_mut();
            let gone = mounted
                .iter()
                .copied()
                .filter(|id| tree.get(*id).is_none())
                .collect();
            mounted.retain(|id| tree.get(*id).is_some());
            gone
        };
        gone.sort_unstable_by(|a, b| b.cmp(a));
        for id in gone {
            self.backend.remove(id);
        }
        self.backend.commit(&tree);
        ids
    }

    /// Forget every native view and make them again, for when the platform threw them away.
    pub(crate) fn remount(&self) {
        self.mounted.borrow_mut().clear();
        let tree = self.tree.borrow();
        if tree.get(Tree::ROOT).is_some() {
            self.mount_in(Tree::ROOT, &tree);
            self.backend.commit(&tree);
        }
    }

    /// Make the native views for a list row if it doesn't have them yet.
    pub(crate) fn mount(&self, id: NodeId) {
        let tree = self.tree.borrow();
        if !self.is_mounted(id) {
            self.mount_in(id, &tree);
        }
    }

    fn is_mounted(&self, id: NodeId) -> bool {
        self.mounted.borrow().contains(&id)
    }

    fn mount_in(&self, id: NodeId, tree: &Tree) {
        let Some(node) = tree.get(id) else { return };
        self.mounted.borrow_mut().insert(id);
        self.backend.create(id, node, tree);
        for child in &node.children {
            if !is_lazy(*child, tree) {
                self.mount_in(*child, tree);
            }
        }
        if !node.children.is_empty() {
            self.backend.set_children(id, node, tree);
        }
    }

    fn sync(&self, id: NodeId, old: &Tree, tree: &Tree, touched: Option<NodeId>) {
        let (Some(before), Some(node)) = (old.get(id), tree.get(id)) else {
            return;
        };
        let force = touched == Some(id);
        let bar_changed = matches!(node.element, Element::Screen(_))
            && old.navigation_bar_hidden(id) != tree.navigation_bar_hidden(id);
        if force || before.element != node.element || before.common != node.common || bar_changed {
            self.backend.update(id, node, tree);
        }
        for child in &node.children {
            if self.is_mounted(*child) {
                self.sync(*child, old, tree, touched);
            } else if !is_lazy(*child, tree) {
                self.mount_in(*child, tree);
            }
        }
        let placement_changed = matches!(node.element, Element::Layers(_))
            && node
                .children
                .iter()
                .any(|id| old.get(*id).map(|n| &n.common) != tree.get(*id).map(|n| &n.common));
        let widths_changed = matches!(node.element, Element::Row(_) | Element::ListRow(_))
            && node.children.iter().any(|id| {
                let width = |n: &Node| (n.common.width, n.common.width_weight);
                old.get(*id).map(width) != tree.get(*id).map(width)
            });
        if force || before.children != node.children || placement_changed || widths_changed {
            self.backend.set_children(id, node, tree);
        }
    }
}

fn is_lazy(id: NodeId, tree: &Tree) -> bool {
    tree.get(id)
        .is_some_and(|node| matches!(node.element, Element::ListRow(_)))
}
