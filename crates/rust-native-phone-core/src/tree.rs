use std::{
    collections::{HashMap, HashSet},
    hash::{BuildHasherDefault, Hasher},
    mem,
};

use crate::{Common, Element};

/// Identifies one native view for as long as it lives.
pub type NodeId = u32;

/// An element in the tree with its place in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// What to draw.
    pub element: Element,
    /// Settings every element has.
    pub common: Common,
    /// The app's name for it, or an empty string.
    pub key: String,
    /// The containing element. The root is its own parent.
    pub parent: NodeId,
    /// Contained elements in order.
    pub children: Vec<NodeId>,
}

/// Everything on screen, by id.
#[derive(Debug, Default)]
pub struct Tree {
    nodes: Vec<Node>,
    places: IdMap<usize>,
    hidden_bars: IdSet,
}

/// A map from ids. Ids count up from one and never come from outside the app, so they don't
/// need the standard library's slower protection against chosen keys.
type IdMap<T> = HashMap<NodeId, T, BuildHasherDefault<IdHasher>>;

/// A set of ids with the same fast hashing.
pub(crate) type IdSet = HashSet<NodeId, BuildHasherDefault<IdHasher>>;

/// Spreads consecutive ids over the whole hash range.
#[derive(Debug, Default)]
pub(crate) struct IdHasher(u64);

impl IdHasher {
    /// The golden ratio as a 64-bit fraction, the usual multiplier for this.
    const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
}

impl Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(Self::SPREAD);
        }
    }

    fn write_u32(&mut self, id: u32) {
        self.0 = (self.0 ^ u64::from(id)).wrapping_mul(Self::SPREAD);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// An element described by the view function, before it has an id.
#[derive(Debug)]
pub(crate) struct Draft {
    pub element: Element,
    pub navigation_bar_hidden: bool,
    pub common: Common,
    pub key: String,
    /// Positions of the children among the drafts, always after their parent. As wide as an
    /// id, so the list can turn into a list of ids without a new allocation.
    pub children: Vec<u32>,
}

impl Tree {
    /// The id of the window.
    pub const ROOT: NodeId = 1;

    /// Look up an element.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.places.get(&id).map(|place| &self.nodes[*place])
    }

    /// Whether this screen suppresses the navigation stack's built-in bar.
    #[must_use]
    pub fn navigation_bar_hidden(&self, id: NodeId) -> bool {
        self.hidden_bars.contains(&id)
    }

    /// Walk outwards from an element's parent to the root.
    pub fn ancestors(&self, id: NodeId) -> impl Iterator<Item = (NodeId, &Node)> {
        let mut current = id;
        std::iter::from_fn(move || {
            let parent = self.get(current)?.parent;
            if parent == current {
                return None;
            }
            current = parent;
            Some((parent, self.get(parent)?))
        })
    }

    /// Whether an element is somewhere inside a list row.
    #[must_use]
    pub fn in_list_row(&self, id: NodeId) -> bool {
        self.ancestors(id)
            .any(|(_, node)| matches!(node.element, Element::ListRow(_)))
    }

    /// Find an element by the key the app gave it.
    #[must_use]
    pub fn find_key(&self, key: &str) -> Option<NodeId> {
        self.places
            .iter()
            .filter(|(_, place)| self.nodes[**place].key == key)
            .map(|(id, _)| *id)
            .min()
    }

    /// Sections and row ids of a list, in order.
    #[must_use]
    pub fn sections(&self, list: NodeId) -> Vec<ListSection> {
        let Some(list) = self.get(list) else {
            return Vec::new();
        };
        list.children
            .iter()
            .filter_map(|id| {
                let rows = self.get(*id)?.children.clone();
                Some(ListSection { id: *id, rows })
            })
            .collect()
    }

    /// Give each draft the id of the element it continues, or a new one.
    pub(crate) fn next(&self, drafts: Vec<Draft>, last_id: &mut NodeId) -> (Self, Vec<NodeId>) {
        let mut ids = vec![0; drafts.len()];
        let mut parents = vec![Self::ROOT; drafts.len()];
        ids[0] = Self::ROOT;
        *last_id = (*last_id).max(Self::ROOT);
        let mut hidden_bars = IdSet::default();
        for (index, draft) in drafts.iter().enumerate() {
            if draft.navigation_bar_hidden {
                hidden_bars.insert(ids[index]);
            }
            if draft.children.is_empty() {
                continue;
            }
            let id = ids[index];
            let mut old = OldChildren::new(self, id);
            for child in draft.children.iter().map(|child| *child as usize) {
                parents[child] = id;
                ids[child] = old.take(&drafts[child]).unwrap_or_else(|| {
                    *last_id += 1;
                    *last_id
                });
            }
        }
        let nodes = drafts
            .into_iter()
            .map(|mut draft| {
                draft.resolve_actions();
                if let Element::DatePicker(picker) = &mut draft.element {
                    picker.resolve();
                }
                if draft.navigation_bar_hidden
                    && let Element::Screen(screen) = &mut draft.element
                {
                    screen.search = None;
                }
                draft
            })
            .zip(parents)
            .map(|(draft, parent)| Node {
                element: draft.element,
                common: draft.common,
                key: draft.key,
                parent,
                children: draft
                    .children
                    .into_iter()
                    .map(|child| ids[child as usize])
                    .collect(),
            })
            .collect();
        let places = ids
            .iter()
            .enumerate()
            .map(|(place, id)| (*id, place))
            .collect();
        (
            Self {
                nodes,
                places,
                hidden_bars,
            },
            ids,
        )
    }
}

/// Children of one element that new drafts can still continue.
struct OldChildren<'tree> {
    tree: &'tree Tree,
    /// Children after the ones that have matched in order so far.
    ahead: &'tree [NodeId],
    /// The same children sorted for lookup, made once something is out of order.
    sorted: Option<Sorted<'tree>>,
}

struct Sorted<'tree> {
    keyed: HashMap<&'tree str, NodeId>,
    unkeyed: Vec<NodeId>,
    cursor: usize,
}

impl<'tree> OldChildren<'tree> {
    fn new(tree: &'tree Tree, parent: NodeId) -> Self {
        Self {
            tree,
            ahead: tree.get(parent).map_or(&[], |node| &node.children),
            sorted: None,
        }
    }

    fn take(&mut self, draft: &Draft) -> Option<NodeId> {
        let tree = self.tree;
        let is_same_kind = |node: &Node| match (&node.element, &draft.element) {
            (Element::Sheet(old), Element::Sheet(new)) => old.full_screen == new.full_screen,
            #[cfg(feature = "media")]
            (Element::Media(old), Element::Media(new)) => old == new,
            (old, new) => mem::discriminant(old) == mem::discriminant(new),
        };
        if self.sorted.is_none()
            && let Some((next, rest)) = self.ahead.split_first()
            && tree
                .get(*next)
                .is_some_and(|node| is_same_kind(node) && node.key == draft.key)
        {
            self.ahead = rest;
            return Some(*next);
        }
        let same_kind = |id: &NodeId| tree.get(*id).is_some_and(is_same_kind);
        let sorted = self
            .sorted
            .get_or_insert_with(|| Sorted::new(tree, self.ahead));
        if !draft.key.is_empty() {
            let id = sorted
                .keyed
                .get(draft.key.as_str())
                .copied()
                .filter(same_kind)?;
            sorted.keyed.remove(draft.key.as_str());
            return Some(id);
        }
        let offset = sorted.unkeyed[sorted.cursor..].iter().position(same_kind)?;
        sorted.cursor += offset + 1;
        Some(sorted.unkeyed[sorted.cursor - 1])
    }
}

impl<'tree> Sorted<'tree> {
    fn new(tree: &'tree Tree, children: &[NodeId]) -> Self {
        let mut keyed = HashMap::new();
        let mut unkeyed = Vec::new();
        for id in children {
            match tree.get(*id) {
                Some(node) if !node.key.is_empty() => {
                    keyed.entry(node.key.as_str()).or_insert(*id);
                }
                _ => unkeyed.push(*id),
            }
        }
        Self {
            keyed,
            unkeyed,
            cursor: 0,
        }
    }
}

/// The rows of one list section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSection {
    /// The section's element.
    pub id: NodeId,
    /// The rows' elements in order.
    pub rows: Vec<NodeId>,
}

/// Rows and sections to animate in and out of a list.
///
/// Deletions use positions from before the change, insertions from after it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ListChanges {
    /// Positions of removed sections.
    pub deleted_sections: Vec<usize>,
    /// Positions of added sections.
    pub inserted_sections: Vec<usize>,
    /// Section and row positions of removed rows.
    pub deleted_rows: Vec<(usize, usize)>,
    /// Section and row positions of added rows.
    pub inserted_rows: Vec<(usize, usize)>,
}

/// Find the insertions and deletions between two versions of a list.
///
/// Returns `None` if anything that stayed also changed order, which needs a full reload.
#[must_use]
pub fn list_changes(old: &[ListSection], new: &[ListSection]) -> Option<ListChanges> {
    let mut changes = ListChanges::default();
    let old_ids: Vec<NodeId> = old.iter().map(|section| section.id).collect();
    let new_ids: Vec<NodeId> = new.iter().map(|section| section.id).collect();
    (changes.deleted_sections, changes.inserted_sections) = order_changes(&old_ids, &new_ids)?;

    let new_positions: HashMap<NodeId, usize> = new_ids
        .iter()
        .enumerate()
        .map(|(position, id)| (*id, position))
        .collect();
    for (old_position, section) in old.iter().enumerate() {
        let Some(&new_position) = new_positions.get(&section.id) else {
            continue;
        };
        let (deleted, inserted) = order_changes(&section.rows, &new[new_position].rows)?;
        changes
            .deleted_rows
            .extend(deleted.into_iter().map(|row| (old_position, row)));
        changes
            .inserted_rows
            .extend(inserted.into_iter().map(|row| (new_position, row)));
    }
    Some(changes)
}

fn order_changes(old: &[NodeId], new: &[NodeId]) -> Option<(Vec<usize>, Vec<usize>)> {
    let old_set: HashSet<NodeId> = old.iter().copied().collect();
    let new_set: HashSet<NodeId> = new.iter().copied().collect();
    let kept_before = old.iter().filter(|id| new_set.contains(id));
    let kept_after = new.iter().filter(|id| old_set.contains(id));
    if !kept_before.eq(kept_after) {
        return None;
    }
    let missing = |ids: &[NodeId], set: &HashSet<NodeId>| {
        ids.iter()
            .enumerate()
            .filter(|(_, id)| !set.contains(id))
            .map(|(position, _)| position)
            .collect()
    };
    Some((missing(old, &new_set), missing(new, &old_set)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{View, view::Drafts};

    fn build(view: impl FnOnce(&mut View<()>)) -> Vec<Draft> {
        let mut v = View::new();
        view(&mut v);
        let (Drafts(drafts), _) = v.finish();
        drafts
    }

    fn children(tree: &Tree, id: NodeId) -> Vec<NodeId> {
        tree.get(id).expect("node exists").children.clone()
    }

    #[test]
    fn keeps_ids_of_keyed_children_that_move() {
        let mut last = 0;
        let rows = |order: [u32; 3]| {
            build(|v| {
                for n in order {
                    v.label(n.to_string()).key(n);
                }
            })
        };
        let (first, _) = Tree::default().next(rows([1, 2, 3]), &mut last);
        let (second, _) = first.next(rows([3, 1, 2]), &mut last);
        let before = children(&first, Tree::ROOT);
        let after = children(&second, Tree::ROOT);
        assert_eq!(after, [before[2], before[0], before[1]]);
    }

    #[test]
    fn unkeyed_children_continue_the_next_sibling_of_the_same_kind() {
        let mut last = 0;
        let (first, _) = Tree::default().next(
            build(|v| {
                v.label("gone");
                v.button("Stay", ());
            }),
            &mut last,
        );
        let (second, _) = first.next(
            build(|v| {
                v.spacer();
                v.button("Stay", ());
            }),
            &mut last,
        );
        let before = children(&first, Tree::ROOT);
        let after = children(&second, Tree::ROOT);
        assert_eq!(after[1], before[1], "the button keeps its native view");
        assert!(!before.contains(&after[0]), "the spacer is new");
    }

    #[test]
    fn a_key_reused_for_another_kind_gets_a_new_id() {
        let mut last = 0;
        let (first, _) = Tree::default().next(
            build(|v| {
                v.label("a").key("x");
            }),
            &mut last,
        );
        let (second, _) = first.next(
            build(|v| {
                v.button("a", ()).key("x");
            }),
            &mut last,
        );
        assert_ne!(children(&first, Tree::ROOT), children(&second, Tree::ROOT));
    }

    fn section(id: NodeId, rows: &[NodeId]) -> ListSection {
        ListSection {
            id,
            rows: rows.to_vec(),
        }
    }

    #[test]
    fn list_changes_use_old_positions_for_deletes_and_new_ones_for_inserts() {
        let old = [section(1, &[10, 11, 12]), section(2, &[20])];
        let new = [section(3, &[30]), section(1, &[10, 12, 13])];
        assert_eq!(
            list_changes(&old, &new),
            Some(ListChanges {
                deleted_sections: vec![1],
                inserted_sections: vec![0],
                deleted_rows: vec![(0, 1)],
                inserted_rows: vec![(1, 2)],
            })
        );
    }

    #[test]
    fn reordered_rows_ask_for_a_reload() {
        let old = [section(1, &[10, 11])];
        let new = [section(1, &[11, 10])];
        assert_eq!(list_changes(&old, &new), None);
    }
}
