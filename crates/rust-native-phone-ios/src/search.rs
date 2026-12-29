use objc2::{MainThreadOnly, runtime::ProtocolObject};
use objc2_foundation::NSString;
use objc2_ui_kit::UISearchController;
use rust_native_phone_core::{Element, NodeId, Search, Slot, Value};

use crate::{
    application::{runtime, send},
    page::Page,
};

pub(crate) fn apply(page: &Page, search: Option<&Search>) {
    let item = page.navigationItem();
    let Some(search) = search else {
        if let Some(controller) = item.searchController() {
            controller.setSearchResultsUpdater(None);
            controller.setActive(false);
            item.setSearchController(None);
            page.setDefinesPresentationContext(false);
        }
        return;
    };
    let controller = item.searchController().unwrap_or_else(|| {
        let controller = UISearchController::initWithSearchResultsController(
            UISearchController::alloc(page.mtm()),
            None,
        );
        controller.setObscuresBackgroundDuringPresentation(false);
        controller.setHidesNavigationBarDuringPresentation(false);
        page.setDefinesPresentationContext(true);
        item.setHidesSearchBarWhenScrolling(false);
        item.setSearchController(Some(&controller));
        controller
    });
    let bar = controller.searchBar();
    bar.setPlaceholder(Some(&NSString::from_str(&search.placeholder)));
    if bar
        .text()
        .is_none_or(|text| text.to_string() != search.text)
    {
        bar.setText(Some(&NSString::from_str(&search.text)));
    }
    if controller.searchResultsUpdater().is_none() {
        controller.setSearchResultsUpdater(Some(ProtocolObject::from_ref(page)));
    }
}

pub(crate) fn changed(id: NodeId, controller: &UISearchController) {
    let text = controller
        .searchBar()
        .text()
        .map(|text| text.to_string())
        .unwrap_or_default();
    let edited = matches!(
        runtime().renderer().tree().get(id).map(|node| &node.element),
        Some(Element::Screen(screen)) if screen.search.as_ref().is_some_and(|search| search.text != text)
    );
    if edited {
        send(id, Slot::Change, Value::Text(text));
    }
}
