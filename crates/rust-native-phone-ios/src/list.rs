use std::{cell::RefCell, collections::HashMap};

use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSArray, NSIndexPath, NSIndexSet, NSInteger, NSMutableIndexSet, NSObject, NSString,
};
use objc2_ui_kit::{
    NSIndexPathUIKitAdditions, NSLayoutConstraint, NSObjectUIAccessibility,
    UIAccessibilityTraitButton, UIAccessibilityTraitNone, UIContextualAction,
    UIContextualActionStyle, UIControlEvents, UIListContentConfiguration,
    UIListContentTextTransform, UIRefreshControl, UIScrollViewDelegate, UIStackView,
    UIStackViewAlignment, UISwipeActionsConfiguration, UITableView, UITableViewAutomaticDimension,
    UITableViewCell, UITableViewCellAccessoryType, UITableViewCellSelectionStyle,
    UITableViewCellStyle, UITableViewDataSource, UITableViewDelegate, UITableViewHeaderFooterView,
    UITableViewRowAnimation, UITableViewScrollPosition, UITableViewSelfSizingInvalidation,
    UITableViewStyle, UIView,
};
use rust_native_phone_core::{
    Element, List, ListSection, NodeId, Role, Row, Slot, Tree, Value, list_changes,
};

use crate::{
    application::{runtime, send},
    backend::{Gestures, Mounted},
    controls::Target,
};

/// The smallest comfortable height for a row's content.
const ROW_HEIGHT: f64 = 36.0;
/// Space above and below a row's content.
const ROW_MARGIN: f64 = 8.0;

/// A native table and the rows it currently shows.
pub(crate) struct ListHost {
    table: Retained<UITableView>,
    source: Retained<TableSource>,
    refresh: RefCell<Option<(Retained<UIRefreshControl>, Retained<Target>)>>,
}

impl ListHost {
    pub(crate) fn new(mtm: MainThreadMarker) -> Self {
        let zero = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
        let table = UITableView::initWithFrame_style(
            UITableView::alloc(mtm),
            zero,
            UITableViewStyle::InsetGrouped,
        );
        table.setTranslatesAutoresizingMaskIntoConstraints(false);
        table.setSelfSizingInvalidation(
            UITableViewSelfSizingInvalidation::EnabledIncludingConstraints,
        );
        let source = TableSource::new(mtm);
        table.setDataSource(Some(ProtocolObject::from_ref(&*source)));
        // SAFETY: The delegate is kept alive next to the table.
        unsafe { table.setDelegate(Some(ProtocolObject::from_ref(&*source))) };
        Self {
            table,
            source,
            refresh: RefCell::default(),
        }
    }

    pub(crate) fn view(&self) -> Retained<UIView> {
        Retained::into_super(Retained::into_super(self.table.clone()))
    }

    pub(crate) fn apply(&self, id: NodeId, list: &List, mtm: MainThreadMarker) {
        crate::scrolling::keyboard(&self.table, list.dismiss_keyboard_on_drag);
        let mut refresh = self.refresh.borrow_mut();
        let Some(refreshing) = list.refreshing else {
            if refresh.take().is_some() {
                self.table.setRefreshControl(None);
            }
            return;
        };
        let (control, _) = refresh.get_or_insert_with(|| {
            let control = UIRefreshControl::new(mtm);
            let target = Target::new(id, mtm);
            target.listen(&control, sel!(refresh:), UIControlEvents::ValueChanged);
            self.table.setRefreshControl(Some(&control));
            (control, target)
        });
        if !refreshing && control.isRefreshing() {
            control.endRefreshing();
        }
    }

    pub(crate) fn reveal(&self, id: NodeId, animated: bool) {
        let found = self
            .source
            .ivars()
            .sections
            .borrow()
            .iter()
            .enumerate()
            .find_map(|(section, group)| {
                let row = group.rows.iter().position(|row| *row == id)?;
                Some(NSIndexPath::indexPathForRow_inSection(
                    row.cast_signed(),
                    section.cast_signed(),
                ))
            });
        if let Some(path) = found {
            self.table.scrollToRowAtIndexPath_atScrollPosition_animated(
                &path,
                UITableViewScrollPosition::None,
                animated,
            );
        }
    }

    /// Animate from the rows on screen to the ones in `tree`.
    pub(crate) fn show(&self, id: NodeId, tree: &Tree) {
        let next = tree.sections(id);
        let titles = titles(&next, tree);
        let source = self.source.ivars();
        source.titles.replace(titles);
        let changes = {
            let current = source.sections.borrow();
            if *current == next {
                None
            } else {
                Some(list_changes(&current, &next))
            }
        };
        match changes {
            None => {}
            Some(Some(changes)) if self.table.window().is_some() => {
                let table = self.table.clone();
                let source = self.source.clone();
                let next = RefCell::new(Some(next));
                let update = RcBlock::new(move || {
                    if let Some(next) = next.take() {
                        source.ivars().sections.replace(next);
                    }
                    let fade = UITableViewRowAnimation::Automatic;
                    table.deleteSections_withRowAnimation(
                        &index_set(&changes.deleted_sections),
                        fade,
                    );
                    table.insertSections_withRowAnimation(
                        &index_set(&changes.inserted_sections),
                        fade,
                    );
                    table.deleteRowsAtIndexPaths_withRowAnimation(
                        &index_paths(&changes.deleted_rows),
                        fade,
                    );
                    table.insertRowsAtIndexPaths_withRowAnimation(
                        &index_paths(&changes.inserted_rows),
                        fade,
                    );
                });
                self.table
                    .performBatchUpdates_completion(Some(&update), None);
            }
            Some(_) => {
                source.sections.replace(next);
                self.table.reloadData();
            }
        }
        self.source.refresh_titles();
    }
}

fn titles(sections: &[ListSection], tree: &Tree) -> HashMap<NodeId, (String, String)> {
    sections
        .iter()
        .filter_map(|section| match &tree.get(section.id)?.element {
            Element::Section(props) => {
                Some((section.id, (props.header.clone(), props.footer.clone())))
            }
            _ => None,
        })
        .collect()
}

fn index_set(positions: &[usize]) -> Retained<NSIndexSet> {
    let set = NSMutableIndexSet::new();
    for position in positions {
        set.addIndex(*position);
    }
    Retained::into_super(set)
}

fn index_paths(positions: &[(usize, usize)]) -> Retained<NSArray<NSIndexPath>> {
    let paths: Vec<_> = positions
        .iter()
        .map(|(section, row)| {
            NSIndexPath::indexPathForRow_inSection(row.cast_signed(), section.cast_signed())
        })
        .collect();
    NSArray::from_retained_slice(&paths)
}

/// A table cell that belongs to one row for as long as the row exists.
pub(crate) struct RowHost {
    cell: Retained<UITableViewCell>,
    stack: Retained<UIStackView>,
    gestures: Gestures,
}

impl RowHost {
    pub(crate) fn new(mtm: MainThreadMarker) -> Self {
        let cell = UITableViewCell::initWithStyle_reuseIdentifier(
            UITableViewCell::alloc(mtm),
            UITableViewCellStyle::Default,
            None,
        );
        let stack = UIStackView::new(mtm);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        stack.setAlignment(UIStackViewAlignment::Center);
        stack.setSpacing(12.0);
        let content = cell.contentView();
        content.addSubview(&stack);
        let margins = content.layoutMarginsGuide();
        let bottom = stack
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&content.bottomAnchor(), -ROW_MARGIN);
        bottom.setPriority(999.0);
        let constraints = [
            stack
                .topAnchor()
                .constraintEqualToAnchor_constant(&content.topAnchor(), ROW_MARGIN),
            bottom,
            stack
                .leadingAnchor()
                .constraintEqualToAnchor(&margins.leadingAnchor()),
            stack
                .trailingAnchor()
                .constraintEqualToAnchor(&margins.trailingAnchor()),
            stack
                .heightAnchor()
                .constraintGreaterThanOrEqualToConstant(ROW_HEIGHT),
        ];
        NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints), mtm);
        Self {
            cell,
            stack,
            gestures: Gestures::default(),
        }
    }

    pub(crate) fn cell(&self) -> &UITableViewCell {
        &self.cell
    }

    pub(crate) fn stack(&self) -> &UIStackView {
        &self.stack
    }

    /// The table itself reports taps, so only long presses need a recognizer.
    pub(crate) fn apply(&self, id: NodeId, row: &Row) {
        self.gestures
            .set(id, &self.cell, false, row.holdable, &row.menu);
        self.cell.setSelectionStyle(if row.tappable {
            UITableViewCellSelectionStyle::Default
        } else {
            UITableViewCellSelectionStyle::None
        });
        // SAFETY: The traits are constants that UIKit sets before the app launches.
        let traits = unsafe {
            if row.tappable {
                UIAccessibilityTraitButton
            } else {
                UIAccessibilityTraitNone
            }
        };
        self.cell.setAccessibilityTraits(traits, self.cell.mtm());
        self.cell.setAccessoryType(if row.chevron {
            UITableViewCellAccessoryType::DisclosureIndicator
        } else {
            UITableViewCellAccessoryType::None
        });
    }
}

#[derive(Default)]
pub(crate) struct TableState {
    sections: RefCell<Vec<ListSection>>,
    titles: RefCell<HashMap<NodeId, (String, String)>>,
    headers: RefCell<HashMap<(NodeId, Side), Retained<UITableViewHeaderFooterView>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Header,
    Footer,
}

define_class!(
    // SAFETY: `NSObject` may be subclassed and `TableSource` doesn't implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPTableSource"]
    #[ivars = TableState]
    pub(crate) struct TableSource;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for TableSource {}

    // SAFETY: The signatures match UIKit's.
    unsafe impl UITableViewDataSource for TableSource {
        #[unsafe(method(numberOfSectionsInTableView:))]
        fn section_count(&self, _table: &UITableView) -> NSInteger {
            self.ivars().sections.borrow().len().cast_signed()
        }

        #[unsafe(method(tableView:numberOfRowsInSection:))]
        fn row_count(&self, _table: &UITableView, section: NSInteger) -> NSInteger {
            let sections = self.ivars().sections.borrow();
            sections
                .get(section.cast_unsigned())
                .map_or(0, |section| section.rows.len().cast_signed())
        }

        #[unsafe(method_id(tableView:cellForRowAtIndexPath:))]
        fn cell(&self, _table: &UITableView, path: &NSIndexPath) -> Retained<UITableViewCell> {
            let mounted = self.row_at(path).and_then(|id| {
                let runtime = runtime();
                runtime.mount(id);
                runtime.backend().get(id)
            });
            match mounted.as_deref() {
                Some(Mounted::Row(row)) => row.cell.clone(),
                _ => UITableViewCell::new(self.mtm()),
            }
        }
    }

    // SAFETY: The protocol's methods are all optional.
    unsafe impl UIScrollViewDelegate for TableSource {}

    // SAFETY: The signatures match UIKit's.
    unsafe impl UITableViewDelegate for TableSource {
        #[unsafe(method(tableView:willDisplayCell:forRowAtIndexPath:))]
        fn will_display(&self, _: &UITableView, _: &UITableViewCell, path: &NSIndexPath) {
            if let Some(id) = self.row_at(path) {
                let runtime = runtime();
                runtime
                    .backend()
                    .animations
                    .resume_row(id, &runtime.renderer().tree());
            }
        }

        #[unsafe(method(tableView:didSelectRowAtIndexPath:))]
        fn did_select(&self, table: &UITableView, path: &NSIndexPath) {
            table.deselectRowAtIndexPath_animated(path, true);
            if let Some(row) = self.row_at(path) {
                send(row, Slot::Press, Value::None);
            }
        }

        #[unsafe(method_id(tableView:viewForHeaderInSection:))]
        fn header(&self, _table: &UITableView, section: NSInteger) -> Option<Retained<UIView>> {
            self.title_view(section, Side::Header)
        }

        #[unsafe(method_id(tableView:viewForFooterInSection:))]
        fn footer(&self, _table: &UITableView, section: NSInteger) -> Option<Retained<UIView>> {
            self.title_view(section, Side::Footer)
        }

        #[unsafe(method(tableView:heightForHeaderInSection:))]
        fn header_height(&self, _table: &UITableView, section: NSInteger) -> f64 {
            self.title_height(section, Side::Header)
        }

        #[unsafe(method(tableView:heightForFooterInSection:))]
        fn footer_height(&self, _table: &UITableView, section: NSInteger) -> f64 {
            self.title_height(section, Side::Footer)
        }

        #[unsafe(method_id(tableView:trailingSwipeActionsConfigurationForRowAtIndexPath:))]
        fn swipes(
            &self,
            _table: &UITableView,
            path: &NSIndexPath,
        ) -> Option<Retained<UISwipeActionsConfiguration>> {
            self.row_at(path).and_then(|row| self.swipe_actions(row))
        }
    }
);

impl TableSource {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TableState::default());
        // SAFETY: `init` is the designated initializer of `NSObject`.
        unsafe { msg_send![super(this), init] }
    }

    fn row_at(&self, path: &NSIndexPath) -> Option<NodeId> {
        let sections = self.ivars().sections.borrow();
        let section = sections.get(path.section().cast_unsigned())?;
        section.rows.get(path.row().cast_unsigned()).copied()
    }

    fn title(&self, section: NodeId, side: Side) -> String {
        let titles = self.ivars().titles.borrow();
        let Some((header, footer)) = titles.get(&section) else {
            return String::new();
        };
        match side {
            Side::Header => header.clone(),
            Side::Footer => footer.clone(),
        }
    }

    fn title_height(&self, section: NSInteger, side: Side) -> f64 {
        /// The gap UIKit leaves between groups that have no title.
        const GAP: f64 = 18.0;
        let id = {
            let sections = self.ivars().sections.borrow();
            sections
                .get(section.cast_unsigned())
                .map(|section| section.id)
        };
        match (id.map(|id| self.title(id, side)), side) {
            // SAFETY: The dimension is a constant that UIKit sets before the app launches.
            (Some(title), _) if !title.is_empty() => unsafe { UITableViewAutomaticDimension },
            (_, Side::Header) => GAP,
            (_, Side::Footer) => f64::MIN_POSITIVE,
        }
    }

    fn title_view(&self, section: NSInteger, side: Side) -> Option<Retained<UIView>> {
        let id = self
            .ivars()
            .sections
            .borrow()
            .get(section.cast_unsigned())?
            .id;
        let title = self.title(id, side);
        if title.is_empty() {
            return None;
        }
        let mtm = self.mtm();
        let view = {
            let mut headers = self.ivars().headers.borrow_mut();
            headers
                .entry((id, side))
                .or_insert_with(|| UITableViewHeaderFooterView::new(mtm))
                .clone()
        };
        set_title(&view, &title, side, mtm);
        Some(Retained::into_super(view))
    }

    /// Bring titles that are already on screen up to date.
    fn refresh_titles(&self) {
        let live: Vec<NodeId> = {
            let sections = self.ivars().sections.borrow();
            sections.iter().map(|section| section.id).collect()
        };
        let mut headers = self.ivars().headers.borrow_mut();
        headers.retain(|(id, _), _| live.contains(id));
        for ((id, side), view) in headers.iter() {
            set_title(view, &self.title(*id, *side), *side, self.mtm());
        }
    }

    fn swipe_actions(&self, row: NodeId) -> Option<Retained<UISwipeActionsConfiguration>> {
        let runtime = runtime();
        let tree = runtime.renderer().tree();
        let Element::ListRow(props) = &tree.get(row)?.element else {
            return None;
        };
        let mtm = self.mtm();
        let actions: Vec<_> = (0_u8..)
            .zip(&props.swipes)
            .map(|(position, swipe)| {
                let handler = RcBlock::new(
                    move |_: std::ptr::NonNull<UIContextualAction>,
                          _: std::ptr::NonNull<UIView>,
                          done: std::ptr::NonNull<
                        block2::DynBlock<dyn Fn(objc2::runtime::Bool)>,
                    >| {
                        send(row, Slot::Swipe(position), Value::None);
                        // SAFETY: UIKit passes a valid block for the duration of the call.
                        unsafe { done.as_ref() }.call((objc2::runtime::Bool::YES,));
                    },
                );
                let style = match swipe.role {
                    Role::Destructive => UIContextualActionStyle::Destructive,
                    Role::Normal => UIContextualActionStyle::Normal,
                };
                // SAFETY: UIKit copies the block before this returns.
                unsafe {
                    UIContextualAction::contextualActionWithStyle_title_handler(
                        style,
                        Some(&NSString::from_str(&swipe.title)),
                        RcBlock::as_ptr(&handler),
                        mtm,
                    )
                }
            })
            .collect();
        if actions.is_empty() {
            return None;
        }
        Some(UISwipeActionsConfiguration::configurationWithActions(
            &NSArray::from_retained_slice(&actions),
            mtm,
        ))
    }
}

#[expect(deprecated, reason = "the replacement needs iOS 18")]
fn set_title(view: &UITableViewHeaderFooterView, title: &str, side: Side, mtm: MainThreadMarker) {
    let content = match side {
        Side::Header => UIListContentConfiguration::groupedHeaderConfiguration(mtm),
        Side::Footer => UIListContentConfiguration::groupedFooterConfiguration(mtm),
    };
    content.setText(Some(&NSString::from_str(title)));
    content
        .textProperties()
        .setTransform(UIListContentTextTransform::None);
    view.setContentConfiguration(Some(ProtocolObject::from_ref(&*content)));
}
