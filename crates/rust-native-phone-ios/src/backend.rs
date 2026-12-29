use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    mem,
    rc::Rc,
};

use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSArray, NSObject, NSString, ns_string};
use objc2_ui_kit::{
    NSDirectionalEdgeInsets, NSLayoutConstraint, NSObjectUIAccessibility, UIBarButtonItem,
    UIFontTextStyleHeadline, UIFontTextStyleLargeTitle, UIGestureRecognizer,
    UILayoutConstraintAxis, UIModalPresentationStyle, UINavigationController,
    UINavigationControllerDelegate, UINavigationItemLargeTitleDisplayMode, UIScrollView,
    UISheetPresentationControllerDetent, UISheetPresentationControllerDetentResolutionContext,
    UIStackView, UIStackViewAlignment, UIStackViewSpacingUseDefault, UITabBarController,
    UITabBarControllerDelegate, UITabBarItem, UIView, UIViewController,
};
use rust_native_phone_core::{
    Action, ActionSide, Align, Backend, Common, Config, Detent, Effect, EffectKind, Element, Node,
    NodeId, Slot, Stack, Tree, Value,
};

use crate::{
    animation::Animations,
    application::{runtime, send},
    controls::{Control, Target, fit_in_row, new_spacer, share_evenly},
    drag_sheet::Panel,
    drawing::apply_surface,
    effects,
    layers::LayersView,
    list::{ListHost, RowHost},
    navigation::NavigationBar,
    page::{Backdrop, Edge, Page},
    scrolling, style,
};

/// Stretches a page's content to the bottom, but only if something in it can grow.
pub(crate) const FILL_PRIORITY: f32 = 200.0;
/// Keeps rows as low as their content. Stronger than filling the page.
const ROW_PRIORITY: f32 = 240.0;

/// The native side of one element.
pub(crate) enum Mounted {
    Page(Retained<Page>),
    Split(Retained<objc2_ui_kit::UISplitViewController>),
    Layers(Retained<LayersView>),
    DragSheet(Retained<Panel>),
    Navigation {
        controller: Retained<UINavigationController>,
        delegate: Retained<Watcher>,
    },
    Tabs {
        controller: Retained<UITabBarController>,
        _delegate: Retained<Watcher>,
    },
    Action {
        item: Retained<UIBarButtonItem>,
        _target: Retained<Target>,
    },
    Stack {
        stack: Retained<UIStackView>,
        gestures: Gestures,
    },
    Scroll {
        scroll: Retained<UIScrollView>,
        stack: Retained<UIStackView>,
        gestures: Gestures,
    },
    List(ListHost),
    Map(Retained<crate::map::MapHost>),
    #[cfg(feature = "media")]
    Media(crate::media::Player),
    Section,
    Row(RowHost),
    Control(Control),
}

impl Mounted {
    pub(crate) fn controller(&self) -> Option<&UIViewController> {
        match self {
            Self::Page(page) => Some(page),
            Self::Split(controller) => Some(controller),
            Self::Navigation { controller, .. } => Some(controller),
            Self::Tabs { controller, .. } => Some(controller),
            _ => None,
        }
    }

    pub(crate) fn view(&self) -> Option<Retained<UIView>> {
        match self {
            Self::Page(_) | Self::Split(_) | Self::Navigation { .. } | Self::Tabs { .. } => {
                self.controller().and_then(UIViewController::view)
            }
            Self::Stack { stack, .. } => Some(Retained::into_super(stack.clone())),
            Self::Scroll { scroll, .. } => Some(Retained::into_super(scroll.clone())),
            Self::Layers(layers) => Some(Retained::into_super(layers.clone())),
            Self::DragSheet(panel) => Some(panel.view()),
            Self::List(list) => Some(list.view()),
            Self::Map(map) => Some(Retained::into_super(map.clone())),
            #[cfg(feature = "media")]
            Self::Media(player) => player.view(),
            Self::Control(control) => Some(control.view()),
            Self::Action { .. } | Self::Section | Self::Row(_) => None,
        }
    }
}

/// Recognizes taps and long presses on views that aren't controls, once they are wanted.
#[derive(Default)]
pub(crate) struct Gestures {
    extra: crate::gestures::Interactions,
    menu: RefCell<Option<crate::menus::ContextMenu>>,
    tap: RefCell<Option<Gesture>>,
    hold: RefCell<Option<Gesture>>,
}

struct Gesture {
    recognizer: Retained<UIGestureRecognizer>,
    _target: Retained<Target>,
}

impl Gestures {
    pub(crate) fn set(&self, id: NodeId, view: &UIView, element: &Element) {
        let (tap, hold, titles) = match element {
            Element::ListRow(row) => (false, row.holdable, &row.menu),
            Element::Row(stack)
            | Element::Column(stack)
            | Element::Scroll(stack)
            | Element::HorizontalScroll(stack) => (stack.tappable, stack.holdable, &stack.menu),
            _ => return,
        };
        if titles.is_empty() {
            if let Some(menu) = self.menu.take() {
                menu.detach(view);
            }
        } else {
            self.menu
                .borrow_mut()
                .get_or_insert_with(|| crate::menus::ContextMenu::attach(id, view));
        }
        let hold = hold && titles.is_empty();
        let tap = tap && !element.gestures().is_some_and(|g| g.double_tap);
        for (gesture, wanted, make) in [
            (&self.tap, tap, Target::tap_recognizer as fn(&Target) -> _),
            (&self.hold, hold, Target::hold_recognizer),
        ] {
            let mut gesture = gesture.borrow_mut();
            if gesture.is_none() && wanted {
                let target = Target::new(id, view.mtm());
                let recognizer = make(&target);
                view.addGestureRecognizer(&recognizer);
                *gesture = Some(Gesture {
                    recognizer,
                    _target: target,
                });
            }
            if let Some(gesture) = gesture.as_ref() {
                gesture.recognizer.setEnabled(wanted);
            }
        }
        self.extra.apply(id, view, element);
    }
}

/// Sheets and dialogs, which UIKit can only change one at a time.
#[derive(Default)]
struct Overlays {
    open: Vec<NodeId>,
    wanted: Vec<NodeId>,
    waiting: Vec<Effect>,
    moving: bool,
}

/// Draws the app with UIKit.
pub(crate) struct Uikit {
    pub(crate) animations: Animations,
    mtm: MainThreadMarker,
    root: Retained<Page>,
    begun: Cell<bool>,
    config: Cell<Config>,
    mounted: RefCell<HashMap<NodeId, Rc<Mounted>>>,
    frames: RefCell<HashMap<NodeId, Vec<Retained<NSLayoutConstraint>>>>,
    fillers: RefCell<HashMap<NodeId, Retained<UIView>>>,
    changed_lists: RefCell<BTreeSet<NodeId>>,
    overlays: RefCell<Overlays>,
    focus: Cell<Option<NodeId>>,
    accessibility: crate::accessibility::Overrides,
}

impl Uikit {
    pub(crate) fn new(mtm: MainThreadMarker) -> Self {
        Self {
            animations: Animations::default(),
            mtm,
            root: Page::new(Tree::ROOT, Backdrop::Page, mtm),
            begun: Cell::new(false),
            config: Cell::default(),
            mounted: RefCell::default(),
            frames: RefCell::default(),
            fillers: RefCell::default(),
            changed_lists: RefCell::default(),
            overlays: RefCell::default(),
            focus: Cell::new(None),
            accessibility: Default::default(),
        }
    }

    pub(crate) fn root(&self) -> &UIViewController {
        &self.root
    }

    /// Whether this is the first window, so the app still has to start.
    pub(crate) fn begin(&self) -> bool {
        !self.begun.replace(true)
    }

    pub(crate) fn has_begun(&self) -> bool {
        self.begun.get()
    }

    pub(crate) fn get(&self, id: NodeId) -> Option<Rc<Mounted>> {
        self.mounted.borrow().get(&id).cloned()
    }

    pub(crate) fn mark_list(&self, id: NodeId) {
        self.changed_lists.borrow_mut().insert(id);
    }

    /// The controller in front of everything else, which is the only one that can present.
    pub(crate) fn front(&self) -> Retained<UIViewController> {
        let mut front: Retained<UIViewController> = Retained::into_super(self.root.clone());
        while let Some(next) = front.presentedViewController() {
            if next.isBeingDismissed() {
                break;
            }
            front = next;
        }
        front
    }

    /// Put the keyboard on the field the app asked for, once its page is on screen.
    pub(crate) fn flush_focus(&self) {
        let Some(id) = self.focus.get() else { return };
        let Some(mounted) = self.get(id) else { return };
        let Mounted::Control(control) = &*mounted else {
            return;
        };
        if control.view().window().is_some() {
            self.focus.set(None);
            control.focus();
        }
    }

    pub(crate) fn sheet_dismissed(&self, id: NodeId) {
        self.overlays.borrow_mut().open.retain(|open| *open != id);
    }

    /// Take one step towards showing the wanted sheets, then continue when it has finished.
    fn move_overlays(&self) {
        let mut overlays = self.overlays.borrow_mut();
        if overlays.moving {
            return;
        }
        let shared = overlays
            .open
            .iter()
            .zip(&overlays.wanted)
            .take_while(|(open, wanted)| open == wanted)
            .count();
        let done = RcBlock::new(|| {
            let runtime = runtime();
            let backend = runtime.backend();
            backend.overlays.borrow_mut().moving = false;
            backend.move_overlays();
        });

        if overlays.open.len() > shared {
            let below = shared.checked_sub(1).map(|index| overlays.open[index]);
            overlays.open.truncate(shared);
            overlays.moving = true;
            drop(overlays);
            let presenter = below
                .and_then(|id| self.get(id))
                .and_then(|sheet| sheet.controller().map(Message::retain))
                .unwrap_or_else(|| Retained::into_super(self.root.clone()));
            presenter.dismissViewControllerAnimated_completion(true, Some(&done));
            return;
        }

        if let Some(&next) = overlays.wanted.get(shared) {
            let Some(sheet) = self.get(next) else { return };
            let Some(controller) = sheet.controller() else {
                return;
            };
            overlays.open.push(next);
            overlays.moving = true;
            drop(overlays);
            self.front()
                .presentViewController_animated_completion(controller, true, Some(&done));
            return;
        }

        let waiting = mem::take(&mut overlays.waiting);
        drop(overlays);
        for effect in waiting {
            effects::perform(self, effect, self.mtm);
        }
    }

    fn child_views(&self, node: &Node, tree: &Tree) -> Vec<(Edge, Retained<UIView>)> {
        let visible = |id: &NodeId| {
            let element = &tree.get(*id)?.element;
            if matches!(element, Element::Sheet(_) | Element::Action(_)) {
                return None;
            }
            Some((Edge::of(element), self.get(*id)?.view()?))
        };
        node.children.iter().filter_map(visible).collect()
    }

    fn stacked_views(&self, node: &Node, tree: &Tree) -> Vec<Retained<UIView>> {
        self.child_views(node, tree)
            .into_iter()
            .map(|(_, view)| view)
            .collect()
    }

    fn show_row(&self, stack: &UIStackView, id: NodeId, node: &Node, tree: &Tree, fills: bool) {
        let mut views = self.stacked_views(node, tree);
        let weight = |child: &NodeId| tree.get(*child)?.common.width_weight;
        let weighted = crate::row_widths::relative(node.children.iter().filter_map(|child| {
            let share = weight(child)?;
            let view = self.get(*child)?.view()?;
            views.contains(&view).then_some((view, share))
        }));
        let stretched = if weighted.is_empty() {
            node.children.iter().find(|child| stretches(**child, tree))
        } else {
            None
        };
        let is_filled = weighted.is_empty() && stretched.is_none() && fills;
        if is_filled {
            views.push(self.filler(id));
        }
        arrange(stack, &views);
        let name = ns_string!("rnp-width-weight");
        for old in stack.constraints() {
            if old.identifier().is_some_and(|id| &*id == name) {
                old.setActive(false);
            }
        }
        if let Some((anchor, _)) = weighted.first() {
            let grow = anchor
                .widthAnchor()
                .constraintEqualToAnchor(&stack.widthAnchor());
            grow.setPriority(700.0);
            grow.setIdentifier(Some(name));
            grow.setActive(true);
            for (view, ratio) in weighted.iter().skip(1) {
                let width = view
                    .widthAnchor()
                    .constraintEqualToAnchor_multiplier(&anchor.widthAnchor(), *ratio);
                width.setPriority(999.0);
                width.setIdentifier(Some(name));
                width.setActive(true);
            }
        }
        for (place, view) in views.iter().enumerate() {
            // The empty space needs no gap before it. A wide picture would stop short of the edge.
            let is_last = is_filled && place + 2 == views.len();
            let gap = if is_last {
                0.0
            } else {
                UIStackViewSpacingUseDefault
            };
            stack.setCustomSpacing_afterView(gap, view);
        }
        for child in &node.children {
            if let Some(Element::Label(props)) = tree.get(*child).map(|node| &node.element)
                && let Some(mounted) = self.get(*child)
                && let Mounted::Control(Control::Label(label)) = &*mounted
            {
                fit_in_row(
                    label,
                    props,
                    stretched == Some(child) || weight(child).is_some(),
                );
            }
        }
    }

    /// Empty space at the end of a row, so its buttons and icons keep their natural width.
    fn filler(&self, row: NodeId) -> Retained<UIView> {
        self.fillers
            .borrow_mut()
            .entry(row)
            .or_insert_with(|| new_spacer(self.mtm))
            .clone()
    }

    /// Tell UIKit which page owns the controllers inside `node`.
    fn adopt_controllers(&self, id: NodeId, node: &Node, tree: &Tree) {
        let owner = std::iter::once(id)
            .chain(tree.ancestors(id).map(|(ancestor, _)| ancestor))
            .find_map(|id| match self.get(id).as_deref() {
                Some(Mounted::Page(page)) => Some(page.clone()),
                _ => None,
            });
        let Some(owner) = owner else { return };
        for child in &node.children {
            let is_sheet = matches!(
                tree.get(*child).map(|node| &node.element),
                Some(Element::Sheet(_))
            );
            let mounted = self.get(*child);
            let Some(controller) = mounted.as_deref().and_then(Mounted::controller) else {
                continue;
            };
            if !is_sheet && controller.parentViewController().is_none() {
                owner.addChildViewController(controller);
                controller.didMoveToParentViewController(Some(&owner));
            }
        }
    }

    fn show_page(&self, page: &Page, id: NodeId, node: &Node, tree: &Tree) {
        let children = self.child_views(node, tree);
        self.adopt_controllers(id, node, tree);
        let views: Vec<_> = children.iter().map(|(_, view)| view.clone()).collect();
        arrange(page.stack(), &views);
        page.lay_out(&children);
        if matches!(node.element, Element::Screen(_)) {
            self.show_actions(page, node, tree);
        }
    }

    fn show_actions(&self, page: &Page, node: &Node, tree: &Tree) {
        let side = |wanted: ActionSide| -> Vec<Retained<UIBarButtonItem>> {
            node.children
                .iter()
                .filter(|id| {
                    matches!(
                        tree.get(**id).map(|node| &node.element),
                        Some(Element::Action(action)) if action.side == wanted
                    )
                })
                .filter_map(|id| match self.get(*id).as_deref() {
                    Some(Mounted::Action { item, .. }) => Some(item.clone()),
                    _ => None,
                })
                .collect()
        };
        let item = page.navigationItem();
        let leading = side(ActionSide::Start);
        item.setLeftItemsSupplementBackButton(true);
        item.setLeftBarButtonItems(Some(&NSArray::from_retained_slice(&leading)));
        let mut trailing = side(ActionSide::End);
        trailing.reverse();
        item.setRightBarButtonItems(Some(&NSArray::from_retained_slice(&trailing)));
    }

    fn apply_page(&self, page: &Page, node: &Node) {
        match &node.element {
            Element::Screen(screen) => {
                crate::search::apply(page, screen.search.as_ref());
                let item = page.navigationItem();
                item.setTitle(Some(&NSString::from_str(&screen.title)));
                item.setLargeTitleDisplayMode(if screen.large_title {
                    UINavigationItemLargeTitleDisplayMode::Always
                } else {
                    UINavigationItemLargeTitleDisplayMode::Never
                });
            }
            Element::Tab(tab) => {
                let item = page
                    .tabBarItem()
                    .unwrap_or_else(|| UITabBarItem::new(self.mtm));
                item.setImage(style::symbol(tab.icon).as_deref());
                item.setAccessibilityLabel(Some(&NSString::from_str(&tab.title)), self.mtm);
                let badge = (!tab.badge.is_empty()).then(|| NSString::from_str(&tab.badge));
                item.setBadgeValue(badge.as_deref());
                // SAFETY: `item` is a valid tab bar item.
                unsafe { page.setTabBarItem(Some(&item)) };
            }
            Element::Sheet(sheet) => {
                if sheet.full_screen {
                    return;
                }
                if let Some(presentation) = page.sheetPresentationController() {
                    let detent = |stop| match stop {
                        Detent::Medium => {
                            UISheetPresentationControllerDetent::mediumDetent(self.mtm)
                        }
                        Detent::Large => UISheetPresentationControllerDetent::largeDetent(self.mtm),
                        Detent::Height(points) => {
                            type Context = ProtocolObject<
                                dyn UISheetPresentationControllerDetentResolutionContext,
                            >;
                            let resolver =
                                RcBlock::new(move |context: std::ptr::NonNull<Context>| {
                                    // SAFETY: UIKit provides a valid context for the duration of this call.
                                    f64::from(points.max(1))
                                        .min(unsafe { context.as_ref() }.maximumDetentValue())
                                });
                            let name = NSString::from_str(&format!("height-{points}"));
                            UISheetPresentationControllerDetent::customDetentWithIdentifier_resolver(
                                Some(&name),
                                &resolver,
                                self.mtm,
                            )
                        }
                    };
                    let first = detent(sheet.detent);
                    let opening = first.identifier();
                    let mut stops = vec![first];
                    stops.extend(sheet.expanded.map(detent));
                    presentation.setDetents(&NSArray::from_retained_slice(&stops));
                    presentation.setSelectedDetentIdentifier(Some(&opening));
                    presentation.setPrefersGrabberVisible(sheet.expanded.is_some());
                }
            }
            _ => {}
        }
    }

    fn create_navigation(&self, id: NodeId) -> Mounted {
        let controller = UINavigationController::new(self.mtm);
        let delegate = Watcher::new(id, self.mtm);
        // SAFETY: The delegate is kept alive next to the controller.
        unsafe { controller.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        let bar = controller.navigationBar();
        bar.setPrefersLargeTitles(true);
        if let Some(weight) = self.config.get().title_weight {
            // SAFETY: The text styles are constants that UIKit sets before the app launches.
            let (large, small) = unsafe {
                (
                    style::weighted_font(UIFontTextStyleLargeTitle, weight),
                    style::weighted_font(UIFontTextStyleHeadline, weight),
                )
            };
            let attributes = |font| crate::controls::font_attributes(font);
            // SAFETY: The dictionaries map the font attribute to a font.
            unsafe {
                bar.setLargeTitleTextAttributes(Some(&attributes(&large)));
                bar.setTitleTextAttributes(Some(&attributes(&small)));
            }
        }
        Mounted::Navigation {
            controller,
            delegate,
        }
    }

    fn create_tabs(&self, id: NodeId) -> Mounted {
        let controller = UITabBarController::new(self.mtm);
        let delegate = Watcher::new(id, self.mtm);
        controller.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Mounted::Tabs {
            controller,
            _delegate: delegate,
        }
    }

    fn controllers(&self, node: &Node, tree: &Tree) -> Vec<Retained<UIViewController>> {
        node.children
            .iter()
            .filter(|id| {
                !matches!(
                    tree.get(**id).map(|node| &node.element),
                    Some(Element::Sheet(_))
                )
            })
            .filter_map(|id| self.get(*id)?.controller().map(Message::retain))
            .collect()
    }

    fn apply_frame(&self, id: NodeId, view: &UIView, common: &Common) {
        let mut constraints = Vec::new();
        if let Some(width) = common.width {
            constraints.push(view.widthAnchor().constraintEqualToConstant(width.into()));
        }
        if let Some(height) = common.height {
            constraints.push(view.heightAnchor().constraintEqualToConstant(height.into()));
        }
        let mut frames = self.frames.borrow_mut();
        if let Some(old) = frames.remove(&id) {
            NSLayoutConstraint::deactivateConstraints(
                &NSArray::from_retained_slice(&old),
                self.mtm,
            );
        }
        if !constraints.is_empty() {
            NSLayoutConstraint::activateConstraints(
                &NSArray::from_retained_slice(&constraints),
                self.mtm,
            );
            frames.insert(id, constraints);
        }
    }
}

impl Backend for Uikit {
    fn before_update(&self, tree: &Tree) {
        self.animations.capture(tree);
    }

    fn language(&self) -> String {
        effects::language()
    }

    fn create(&self, id: NodeId, node: &Node, tree: &Tree) {
        let mtm = self.mtm;
        let mounted = match &node.element {
            Element::Root(_) => Mounted::Page(self.root.clone()),
            Element::Split => Mounted::Split(crate::adaptive::split(mtm)),
            Element::Screen(_) | Element::Tab(_) => {
                Mounted::Page(Page::new(id, Backdrop::Page, mtm))
            }
            Element::Sheet(sheet) if sheet.full_screen => {
                let page = Page::new(id, Backdrop::Page, mtm);
                page.setModalPresentationStyle(UIModalPresentationStyle::FullScreen);
                page.setModalInPresentation(true);
                Mounted::Page(page)
            }
            Element::Sheet(_) => {
                let page = Page::new(id, Backdrop::Sheet, mtm);
                if let Some(presentation) = page.presentationController() {
                    // SAFETY: The page outlives its own presentation.
                    unsafe { presentation.setDelegate(Some(ProtocolObject::from_ref(&*page))) };
                }
                Mounted::Page(page)
            }
            Element::Navigation(_) => self.create_navigation(id),
            Element::Tabs(_) => self.create_tabs(id),
            Element::Action(_) => {
                let target = Target::new(id, mtm);
                Mounted::Action {
                    item: target.bar_item(),
                    _target: target,
                }
            }
            Element::Column(_) | Element::Row(_) | Element::Grid(_) => Mounted::Stack {
                stack: new_stack(&node.element, mtm),
                gestures: Gestures::default(),
            },
            Element::Layers(_) => Mounted::Layers(LayersView::new(mtm)),
            Element::DragSheet(_) => Mounted::DragSheet(Panel::new(id, mtm)),
            Element::Scroll(_) | Element::HorizontalScroll(_) => new_scroll(&node.element, mtm),
            Element::List(_) => Mounted::List(ListHost::new(mtm)),
            Element::Map(_) => Mounted::Map(crate::map::MapHost::new(mtm)),
            #[cfg(feature = "media")]
            Element::Media(media) => Mounted::Media(crate::media::Player::new(id, media, mtm)),
            Element::Section(_) => Mounted::Section,
            Element::ListRow(_) => Mounted::Row(RowHost::new(mtm)),
            _ => Mounted::Control(Control::new(id, node, tree, mtm)),
        };
        self.mounted.borrow_mut().insert(id, Rc::new(mounted));
        self.update(id, node, tree);
    }

    fn update(&self, id: NodeId, node: &Node, tree: &Tree) {
        let Some(mounted) = self.get(id) else { return };
        self.accessibility.reset(id);
        match (&*mounted, &node.element) {
            (Mounted::Page(page), _) => {
                self.apply_page(page, node);
                if matches!(node.element, Element::Screen(_))
                    && page.bar_hidden() != tree.navigation_bar_hidden(id)
                {
                    page.set_bar_hidden(tree.navigation_bar_hidden(id));
                    if let Some(Mounted::Navigation {
                        controller,
                        delegate,
                    }) = self.get(node.parent).as_deref()
                        && controller.topViewController().as_deref() == Some(page.as_ref())
                        && !delegate.ivars().stack.transitioning.get()
                    {
                        delegate.ivars().bar.sync(controller);
                    }
                }
            }
            (Mounted::DragSheet(panel), Element::DragSheet(props)) => panel.apply(props),
            (Mounted::Tabs { controller, .. }, Element::Tabs(tabs)) => {
                let count = controller.viewControllers().map_or(0, |all| all.count());
                if tabs.selected < count && controller.selectedIndex() != tabs.selected {
                    controller.setSelectedIndex(tabs.selected);
                }
            }
            (Mounted::Action { item, .. }, Element::Action(action)) => apply_action(item, action),
            (Mounted::Stack { stack, .. }, Element::Grid(grid)) => {
                scrolling::grid(stack, *grid, &self.stacked_views(node, tree));
            }
            (Mounted::Stack { stack, gestures }, Element::Column(props) | Element::Row(props)) => {
                apply_stack(stack, props, matches!(node.element, Element::Row(_)));
                apply_surface(stack, props);
                gestures.set(id, stack, &node.element);
            }
            (
                Mounted::Scroll {
                    scroll,
                    stack,
                    gestures,
                },
                Element::Scroll(props) | Element::HorizontalScroll(props),
            ) => {
                apply_stack(
                    stack,
                    props,
                    matches!(node.element, Element::HorizontalScroll(_)),
                );
                scrolling::keyboard(scroll, props.dismiss_keyboard_on_drag);
                apply_surface(scroll, props);
                gestures.set(id, scroll, &node.element);
            }
            (Mounted::List(list), Element::List(props)) => list.apply(id, props, self.mtm),
            (Mounted::Map(map), Element::Map(props)) => map.apply(props),
            (Mounted::Section, _) => self.mark_list(node.parent),
            (Mounted::Row(row), Element::ListRow(props)) => {
                row.gestures.set(id, row.cell(), &node.element);
                row.apply(props);
            }
            (Mounted::Control(control), _) => control.apply(node),
            _ => {}
        }
        if let Some(view) = mounted.view().filter(|_| mounted.controller().is_none()) {
            self.apply_frame(id, &view, &node.common);
            view.setAlpha(node.common.opacity.unwrap_or(1.0).into());
        }
        self.accessibility.apply(id, node, &mounted);
        self.animations.apply(id, node, &mounted);
        let _ = tree;
    }

    fn set_children(&self, id: NodeId, node: &Node, tree: &Tree) {
        let Some(mounted) = self.get(id) else { return };
        match &*mounted {
            Mounted::Page(page) => self.show_page(page, id, node, tree),
            Mounted::Split(controller) => {
                crate::adaptive::columns(controller, &self.controllers(node, tree));
            }
            Mounted::Layers(layers) => {
                self.adopt_controllers(id, node, tree);
                layers.show(self, node, tree);
            }
            Mounted::DragSheet(panel) => {
                if let Some(scroll) = self.stacked_views(node, tree).first() {
                    panel.content(scroll);
                }
            }
            Mounted::Navigation {
                controller,
                delegate,
            } => {
                let screens = self.controllers(node, tree);
                delegate.ivars().stack.screens.set(screens.len());
                let screens = NSArray::from_retained_slice(&screens);
                if !controller.viewControllers().isEqualToArray(&screens) {
                    let animated = controller.viewControllers().count() > 0
                        && controller
                            .view()
                            .is_some_and(|view| view.window().is_some());
                    controller.setViewControllers_animated(&screens, animated);
                    if !animated {
                        delegate.ivars().bar.sync(controller);
                    }
                }
            }
            Mounted::Tabs { controller, .. } => {
                let pages = NSArray::from_retained_slice(&self.controllers(node, tree));
                let same = controller
                    .viewControllers()
                    .is_some_and(|current| current.isEqualToArray(&pages));
                if !same {
                    controller.setViewControllers(Some(&pages));
                }
                self.update(id, node, tree);
            }
            Mounted::Stack { stack, .. } | Mounted::Scroll { stack, .. } => {
                self.adopt_controllers(id, node, tree);
                let hugged = matches!(
                    tree.get(node.parent).map(|parent| &parent.element),
                    Some(Element::Row(_) | Element::ListRow(_) | Element::Map(_))
                );
                if matches!(node.element, Element::Row(_)) {
                    self.show_row(stack, id, node, tree, !hugged);
                } else if let Element::Grid(grid) = node.element {
                    scrolling::grid(stack, grid, &self.stacked_views(node, tree));
                } else {
                    arrange(stack, &self.stacked_views(node, tree));
                }
            }
            Mounted::Row(row) => {
                self.adopt_controllers(id, node, tree);
                self.show_row(row.stack(), id, node, tree, true);
            }
            Mounted::List(_) => self.mark_list(id),
            Mounted::Map(map) => map.markers(self.stacked_views(node, tree)),
            #[cfg(feature = "media")]
            Mounted::Media(_) => {}
            Mounted::Section => self.mark_list(node.parent),
            Mounted::Action { .. } | Mounted::Control(_) => {}
        }
    }

    fn remove(&self, id: NodeId) {
        self.accessibility.reset(id);
        self.animations.remove(id);
        let removed = self.mounted.borrow_mut().remove(&id);
        if let Some(Mounted::DragSheet(panel)) = removed.as_deref() {
            panel.stop();
        }
        self.frames.borrow_mut().remove(&id);
        self.fillers.borrow_mut().remove(&id);
        self.changed_lists.borrow_mut().remove(&id);
        if self.focus.get() == Some(id) {
            self.focus.set(None);
        }
        let Some(controller) = removed.as_deref().and_then(Mounted::controller) else {
            return;
        };
        let parent = controller.parentViewController();
        if parent.is_some_and(|parent| parent.downcast_ref::<Page>().is_some()) {
            controller.willMoveToParentViewController(None);
            if let Some(view) = controller.view() {
                view.removeFromSuperview();
            }
            controller.removeFromParentViewController();
        }
    }

    fn commit(&self, tree: &Tree) {
        for id in mem::take(&mut *self.changed_lists.borrow_mut()) {
            if let Some(Mounted::List(list)) = self.get(id).as_deref() {
                list.show(id, tree);
            }
        }
        self.animations.commit();
        self.overlays.borrow_mut().wanted = sheets(tree);
        self.move_overlays();
    }

    fn focus(&self, id: NodeId) {
        self.focus.set(Some(id));
        self.flush_focus();
    }

    fn accessibility_focus(&self, id: NodeId) {
        crate::accessibility::focus(id);
    }

    fn scroll_to(&self, container: NodeId, child: NodeId) {
        scrolling::reveal(container, child);
    }

    fn perform(&self, effect: Effect) {
        let presents = matches!(
            effect.kind,
            EffectKind::Dialog(_)
                | EffectKind::Share(_)
                | EffectKind::PickPhoto
                | EffectKind::TakePhoto
        );
        if presents {
            self.overlays.borrow_mut().waiting.push(effect);
            self.move_overlays();
        } else {
            effects::perform(self, effect, self.mtm);
        }
    }

    fn configure(&self, config: Config) {
        self.config.set(config);
    }

    fn watch_location(&self, enabled: bool) {
        crate::location::watch(enabled, self.mtm);
    }
}

/// Whether a child of a row can take up the width that is left.
fn stretches(id: NodeId, tree: &Tree) -> bool {
    let Some(node) = tree.get(id) else {
        return false;
    };
    node.common.width.is_none()
        && match &node.element {
            Element::Button(_)
            | Element::Icon(_)
            | Element::Image(_)
            | Element::Divider(_)
            | Element::Action(_)
            | Element::Sheet(_) => false,
            Element::Toggle(toggle) => !toggle.title.is_empty(),
            Element::Progress(progress) => progress.value.is_some(),
            Element::Row(_) => node.children.iter().any(|child| stretches(*child, tree)),
            _ => true,
        }
}

/// Every described sheet, from the lowest to the topmost.
fn sheets(tree: &Tree) -> Vec<NodeId> {
    fn visit(id: NodeId, tree: &Tree, found: &mut Vec<NodeId>) {
        let Some(node) = tree.get(id) else { return };
        if matches!(node.element, Element::Sheet(_)) {
            found.push(id);
        }
        if !matches!(node.element, Element::List(_)) {
            for child in &node.children {
                visit(*child, tree, found);
            }
        }
    }
    let mut found = Vec::new();
    visit(Tree::ROOT, tree, &mut found);
    found
}

fn apply_action(item: &UIBarButtonItem, action: &Action) {
    let image = action.icon.and_then(style::symbol);
    let title = NSString::from_str(&action.title);
    item.setTitle(image.is_none().then_some(&*title));
    item.setImage(image.as_deref());
    item.setEnabled(action.enabled);
    item.setAccessibilityLabel(Some(&title), item.mtm());
}

fn new_stack(element: &Element, mtm: MainThreadMarker) -> Retained<UIStackView> {
    let stack = UIStackView::new(mtm);
    stack.setTranslatesAutoresizingMaskIntoConstraints(false);
    stack.setLayoutMarginsRelativeArrangement(!matches!(element, Element::Grid(_)));
    stack.setInsetsLayoutMarginsFromSafeArea(false);
    if matches!(element, Element::Row(_) | Element::HorizontalScroll(_)) {
        stack.setAxis(UILayoutConstraintAxis::Horizontal);
        let low = stack.heightAnchor().constraintEqualToConstant(0.0);
        low.setPriority(ROW_PRIORITY);
        low.setActive(true);
    } else {
        stack.setAxis(UILayoutConstraintAxis::Vertical);
    }
    stack
}

fn new_scroll(element: &Element, mtm: MainThreadMarker) -> Mounted {
    let horizontal = matches!(element, Element::HorizontalScroll(_));
    let scroll = crate::drawing::SurfaceScroll::make(mtm);
    scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.setAlwaysBounceVertical(!horizontal);
    scroll.setAlwaysBounceHorizontal(horizontal);
    let stack = new_stack(element, mtm);
    scroll.addSubview(&stack);
    let content = scroll.contentLayoutGuide();
    let frame = scroll.frameLayoutGuide();
    let constraints = [
        stack
            .topAnchor()
            .constraintEqualToAnchor(&content.topAnchor()),
        stack
            .bottomAnchor()
            .constraintEqualToAnchor(&content.bottomAnchor()),
        stack
            .leadingAnchor()
            .constraintEqualToAnchor(&content.leadingAnchor()),
        stack
            .trailingAnchor()
            .constraintEqualToAnchor(&content.trailingAnchor()),
        if horizontal {
            stack
                .heightAnchor()
                .constraintEqualToAnchor(&frame.heightAnchor())
        } else {
            stack
                .widthAnchor()
                .constraintEqualToAnchor(&frame.widthAnchor())
        },
    ];
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints), mtm);
    Mounted::Scroll {
        scroll,
        stack,
        gestures: Gestures::default(),
    }
}

fn apply_stack(stack: &UIStackView, props: &Stack, horizontal: bool) {
    stack.setSpacing(props.spacing.into());
    stack.setAlignment(match props.align {
        Align::Fill => UIStackViewAlignment::Fill,
        Align::Start if horizontal => UIStackViewAlignment::Top,
        Align::Start => UIStackViewAlignment::Leading,
        Align::Center => UIStackViewAlignment::Center,
        Align::End if horizontal => UIStackViewAlignment::Bottom,
        Align::End => UIStackViewAlignment::Trailing,
    });
    stack.setDirectionalLayoutMargins(NSDirectionalEdgeInsets {
        top: props.padding.top.into(),
        leading: props.padding.start.into(),
        bottom: props.padding.bottom.into(),
        trailing: props.padding.end.into(),
    });
}

/// Show exactly `views` in order, touching only what differs.
fn arrange(stack: &UIStackView, views: &[Retained<UIView>]) {
    for old in stack.arrangedSubviews() {
        if !views.contains(&old) {
            stack.removeArrangedSubview(&old);
            old.removeFromSuperview();
        }
    }
    for (index, view) in views.iter().enumerate() {
        let current = stack.arrangedSubviews();
        let in_place = index < current.count() && current.objectAtIndex(index) == *view;
        if !in_place {
            stack.insertArrangedSubview_atIndex(view, index);
        }
    }
    share_evenly(stack);
}

pub(crate) struct WatcherState {
    id: NodeId,
    stack: crate::navigation::Stack,
    bar: NavigationBar,
}

define_class!(
    // SAFETY: `NSObject` may be subclassed and `Watcher` doesn't implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPWatcher"]
    #[ivars = WatcherState]
    pub(crate) struct Watcher;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Watcher {}

    // SAFETY: The signature matches UIKit's.
    unsafe impl UINavigationControllerDelegate for Watcher {
        #[unsafe(method(navigationController:willShowViewController:animated:))]
        fn will_show(
            &self,
            controller: &UINavigationController,
            shown: &UIViewController,
            animated: bool,
        ) {
            self.ivars().stack.transitioning.set(animated);
            NavigationBar::will_show(controller, shown, animated);
        }

        #[unsafe(method(navigationController:didShowViewController:animated:))]
        fn did_show(
            &self,
            controller: &UINavigationController,
            _shown: &UIViewController,
            _animated: bool,
        ) {
            let state = self.ivars();
            state.bar.sync(controller);
            state.stack.did_show(
                || controller.viewControllers().count(),
                || send(state.id, Slot::Back, Value::None),
            );
        }
    }

    // SAFETY: The signature matches UIKit's.
    unsafe impl UITabBarControllerDelegate for Watcher {
        #[unsafe(method(tabBarController:didSelectViewController:))]
        fn did_select(&self, controller: &UITabBarController, _shown: &UIViewController) {
            let index = controller.selectedIndex();
            send(self.ivars().id, Slot::Change, Value::Index(index));
        }
    }
);

impl Watcher {
    fn new(id: NodeId, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(WatcherState {
            id,
            stack: crate::navigation::Stack::default(),
            bar: NavigationBar::default(),
        });
        // SAFETY: `init` is the designated initializer of `NSObject`.
        unsafe { msg_send![super(this), init] }
    }
}
