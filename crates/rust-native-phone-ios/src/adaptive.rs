use std::cell::Cell;

use dispatch2::DispatchQueue;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_foundation::NSObject;
use objc2_ui_kit::{
    UIResponder, UISplitViewController, UISplitViewControllerColumn,
    UISplitViewControllerDisplayMode, UISplitViewControllerSplitBehavior,
    UISplitViewControllerStyle, UITraitCollection, UITraitEnvironment,
    UIUserInterfaceLayoutDirection, UIUserInterfaceSizeClass, UIView, UIViewController, UIWindow,
    UIWindowScene,
};
use rust_native_phone_core::{Event, Insets, Size, SizeClass, WindowMetrics};

use crate::application::send_when_ready;

thread_local! {
    static PENDING: Cell<Option<WindowMetrics>> = const { Cell::new(None) };
}

define_class!(
    // SAFETY: UIWindow supports subclassing. All callbacks run on the main thread.
    #[unsafe(super(UIWindow, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPWindow"]
    pub(crate) struct Window;

    impl Window {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: Calls UIWindow's implementation of this method.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            self.measure();
        }

        #[unsafe(method(safeAreaInsetsDidChange))]
        fn safe_area_changed(&self) {
            // SAFETY: Calls UIWindow's implementation of this method.
            let () = unsafe { msg_send![super(self), safeAreaInsetsDidChange] };
            self.measure();
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn traits_changed(&self, old: Option<&UITraitCollection>) {
            // SAFETY: The signature matches UITraitEnvironment's callback.
            let () = unsafe { msg_send![super(self), traitCollectionDidChange: old] };
            self.measure();
        }
    }
);

impl Window {
    pub(crate) fn for_scene(scene: &UIWindowScene) -> Retained<Self> {
        let this = Self::alloc(scene.mtm());
        // SAFETY: initWithWindowScene: is UIWindow's scene initializer.
        unsafe { msg_send![this, initWithWindowScene: scene] }
    }

    pub(crate) fn measure(&self) {
        let Some(scene) = self.windowScene() else {
            return;
        };
        let window = self.bounds().size;
        if window.width <= 0.0 || window.height <= 0.0 {
            return;
        }
        let screen = scene.screen().bounds().size;
        let area = self.safeAreaInsets();
        let rtl = self.effectiveUserInterfaceLayoutDirection()
            == UIUserInterfaceLayoutDirection::RightToLeft;
        let traits = self.traitCollection();
        // SAFETY: Read the immutable snapshot's size classes on the main thread.
        let (width, height) = unsafe { (traits.horizontalSizeClass(), traits.verticalSizeClass()) };
        let metrics = WindowMetrics {
            screen: Size::new(screen.width as f32, screen.height as f32),
            window: Size::new(window.width as f32, window.height as f32),
            safe_area: Insets {
                top: area.top as f32,
                bottom: area.bottom as f32,
                start: if rtl { area.right } else { area.left } as f32,
                end: if rtl { area.left } else { area.right } as f32,
            },
            width_class: class(width),
            height_class: class(height),
        };
        if PENDING.replace(Some(metrics)).is_none() {
            DispatchQueue::main().exec_async(|| {
                if let Some(metrics) = PENDING.take() {
                    send_when_ready(Event::Window(metrics));
                }
            });
        }
    }
}

fn class(value: UIUserInterfaceSizeClass) -> SizeClass {
    match value {
        UIUserInterfaceSizeClass::Compact => SizeClass::Compact,
        UIUserInterfaceSizeClass::Regular => SizeClass::Regular,
        _ => SizeClass::Unspecified,
    }
}

pub(crate) fn split(mtm: MainThreadMarker) -> Retained<UISplitViewController> {
    let controller = UISplitViewController::initWithStyle(
        UISplitViewController::alloc(mtm),
        UISplitViewControllerStyle::DoubleColumn,
    );
    controller.setPreferredSplitBehavior(UISplitViewControllerSplitBehavior::Tile);
    controller.setPreferredDisplayMode(UISplitViewControllerDisplayMode::OneBesideSecondary);
    controller
}

pub(crate) fn columns(split: &UISplitViewController, children: &[Retained<UIViewController>]) {
    if let [primary, detail] = children {
        split.setViewController_forColumn(Some(primary), UISplitViewControllerColumn::Primary);
        split.setViewController_forColumn(Some(detail), UISplitViewControllerColumn::Secondary);
    }
}
