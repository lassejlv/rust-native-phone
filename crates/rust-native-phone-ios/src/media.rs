use std::{
    cell::{Cell, RefCell},
    ptr::NonNull,
    time::Duration,
};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, NSObjectProtocol, ProtocolObject},
};
use objc2_av_foundation::{
    AVPlayer, AVPlayerItemDidPlayToEndTimeNotification,
    AVPlayerItemFailedToPlayToEndTimeNotification, AVPlayerItemStatus,
    AVPlayerItemTimeJumpedNotification, AVPlayerLayer, AVPlayerStatus, AVPlayerTimeControlStatus,
};
use objc2_avf_audio::{
    AVAudioSession, AVAudioSessionInterruptionNotification, AVAudioSessionInterruptionType,
    AVAudioSessionInterruptionTypeKey, AVAudioSessionMediaServicesWereResetNotification,
    AVAudioSessionRouteChangeNotification, AVAudioSessionRouteChangeReason,
    AVAudioSessionRouteChangeReasonKey, AVAudioSessionSetActiveOptions,
};
use objc2_core_foundation::CGRect;
use objc2_core_media::CMTime;
use objc2_foundation::{
    NSBundle, NSNotification, NSNotificationCenter, NSNotificationName, NSNumber, NSObject,
    NSString, NSURL,
};
use objc2_ui_kit::{
    UIApplication, UIApplicationState, UIApplicationWillResignActiveNotification, UIColor,
    UIResponder, UIView,
};
use rust_native_phone_core::{
    Media, MediaCommand, MediaError, MediaEvent, MediaSource, MediaSourceKind, MediaState, NodeId,
    Slot, Value,
};

use crate::{
    application::{runtime, send},
    backend::Mounted,
};

define_class!(
    // SAFETY: UIView supports a custom backing layer via +layerClass.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPVideoView"]
    struct VideoView;

    impl VideoView {
        #[unsafe(method(layerClass))]
        fn layer_class() -> &'static AnyClass {
            AVPlayerLayer::class()
        }
    }
);

thread_local! {
    static ACTIVE: Cell<usize> = const { Cell::new(0) };
}

pub(crate) struct Player {
    id: NodeId,
    mtm: MainThreadMarker,
    view: Option<Retained<UIView>>,
    source: MediaSource,
    generation: Cell<u64>,
    seek: Cell<Option<Duration>>,
    session: RefCell<Option<Session>>,
}

struct Session {
    player: Retained<AVPlayer>,
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    active: bool,
    completed: bool,
    scheduled: bool,
}

#[derive(Clone, Copy)]
enum Signal {
    Tick,
    Jump,
    Pause,
    End,
    Fail,
}

pub(crate) fn control(key: &str, command: MediaCommand) {
    let id = runtime().renderer().tree().find_key(key);
    if let Some(id) = id {
        with_player(id, |player| player.control(command));
    }
}

fn with_player(id: NodeId, action: impl FnOnce(&Player) -> Option<MediaEvent>) {
    if let Some(Mounted::Media(player)) = runtime().backend().get(id).as_deref()
        && let Some(event) = action(player)
    {
        send(id, Slot::Media, Value::Media(event));
    }
}

fn signal(id: NodeId, generation: u64, signal: Signal) {
    with_player(id, |player| {
        if player.generation.get() != generation {
            return None;
        }
        player.handle(signal)
    });
}

fn url(source: &MediaSource) -> Option<Retained<NSURL>> {
    let (location, value) = source.parts();
    let path = match location {
        MediaSourceKind::Invalid => return None,
        MediaSourceKind::Https => return NSURL::URLWithString(&NSString::from_str(value)),
        MediaSourceKind::File => NSString::from_str(value),
        MediaSourceKind::Asset => {
            let folder = NSBundle::mainBundle().resourcePath()?;
            NSString::from_str(&format!("{folder}/assets/{value}"))
        }
    };
    Some(NSURL::fileURLWithPath_isDirectory(&path, false))
}

impl Player {
    pub(crate) fn new(id: NodeId, media: &Media, mtm: MainThreadMarker) -> Self {
        let view = media.video.then(|| {
            // SAFETY: UIView's designated initializer, called on the main thread.
            let view: Retained<VideoView> =
                unsafe { msg_send![VideoView::alloc(mtm), initWithFrame: CGRect::ZERO] };
            view.setTranslatesAutoresizingMaskIntoConstraints(false);
            view.setBackgroundColor(Some(&UIColor::blackColor()));
            Retained::into_super(view)
        });
        Self {
            id,
            mtm,
            view,
            source: media.source.clone(),
            generation: Cell::new(0),
            seek: Cell::default(),
            session: RefCell::default(),
        }
    }

    pub(crate) fn view(&self) -> Option<Retained<UIView>> {
        self.view.clone()
    }

    fn display(&self, player: Option<&AVPlayer>) {
        if let Some(view) = &self.view
            && let Some(layer) = view.layer().downcast_ref::<AVPlayerLayer>()
        {
            // SAFETY: The player and its backing layer are both main-thread owned.
            unsafe { layer.setPlayer(player) };
        }
    }

    fn control(&self, command: MediaCommand) -> Option<MediaEvent> {
        match command {
            MediaCommand::Pause => return self.handle(Signal::Pause),
            MediaCommand::Seek(position) => self.seek.set(Some(position)),
            MediaCommand::Play => {
                if UIApplication::sharedApplication(self.mtm).applicationState()
                    != UIApplicationState::Active
                {
                    return Some(self.snapshot(MediaState::Paused));
                }
                if self.session.borrow().is_none() {
                    let Some(url) = url(&self.source) else {
                        return self.fail(MediaError::InvalidSource);
                    };
                    let Some(session) = Session::new(self, &url) else {
                        return self.fail(MediaError::Playback);
                    };
                    self.display(Some(&session.player));
                    self.session.replace(Some(session));
                }
            }
        }
        let mut slot = self.session.borrow_mut();
        let session = slot.as_mut()?;
        if command == MediaCommand::Play && !session.active {
            if !session.activate() {
                drop(slot);
                return self.fail(MediaError::AudioFocus);
            }
            if session.completed && self.seek.get().is_none() {
                self.seek.set(Some(Duration::ZERO));
            }
            session.completed = false;
            session.seek_if_ready(self);
            if self.seek.get().is_none() {
                // SAFETY: The player is live and controlled on the main thread.
                unsafe { session.player.play() };
            }
            session.schedule(self);
            drop(slot);
            return Some(self.snapshot(MediaState::Loading));
        }
        if self.seek.get().is_some() {
            session.completed = false;
            if !session.seek_if_ready(self) {
                session.schedule(self);
            }
        }
        None
    }

    fn handle(&self, signal: Signal) -> Option<MediaEvent> {
        let mut slot = self.session.borrow_mut();
        let session = slot.as_mut()?;
        // SAFETY: Status and timing are read from a live AVPlayer on the main thread.
        let state = unsafe {
            let player = &session.player;
            if matches!(signal, Signal::Fail)
                || player.status() == AVPlayerStatus::Failed
                || player.currentItem()?.status() == AVPlayerItemStatus::Failed
            {
                drop(slot);
                return self.fail(MediaError::Playback);
            }
            match signal {
                Signal::End => {
                    session.completed = true;
                    session.pause();
                    MediaState::Completed
                }
                Signal::Pause => {
                    if !session.active {
                        return None;
                    }
                    session.pause();
                    MediaState::Paused
                }
                Signal::Tick | Signal::Jump => {
                    if matches!(signal, Signal::Tick) {
                        session.scheduled = false;
                    }
                    if session.completed {
                        return None;
                    }
                    if session.seek_if_ready(self) && session.active {
                        player.play();
                    }
                    let status = player.timeControlStatus();
                    let ready = player.currentItem()?.status() == AVPlayerItemStatus::ReadyToPlay;
                    if session.active && ready && status == AVPlayerTimeControlStatus::Paused {
                        session.pause();
                    }
                    if session.active || self.seek.get().is_some() {
                        session.schedule(self);
                    }
                    if !session.active {
                        MediaState::Paused
                    } else if status == AVPlayerTimeControlStatus::Playing {
                        MediaState::Playing
                    } else {
                        MediaState::Loading
                    }
                }
                Signal::Fail => unreachable!(),
            }
        };
        drop(slot);
        Some(self.snapshot(state))
    }

    fn snapshot(&self, state: MediaState) -> MediaEvent {
        let mut event = MediaEvent {
            state,
            position: Duration::ZERO,
            duration: None,
        };
        if let Some(session) = self.session.borrow().as_ref() {
            // SAFETY: CMTimeGetSeconds accepts invalid and indefinite times, returning NaN.
            unsafe {
                event.position =
                    Duration::try_from_secs_f64(session.player.currentTime().seconds())
                        .unwrap_or_default();
                event.duration = session
                    .player
                    .currentItem()
                    .and_then(|item| Duration::try_from_secs_f64(item.duration().seconds()).ok());
            }
        }
        event
    }

    fn fail(&self, error: MediaError) -> Option<MediaEvent> {
        self.generation.set(self.generation.get().wrapping_add(1));
        self.display(None);
        self.session.take();
        self.seek.set(None);
        Some(self.snapshot(MediaState::Failed(error)))
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.display(None);
    }
}

impl Session {
    fn new(owner: &Player, url: &NSURL) -> Option<Self> {
        // SAFETY: AVFoundation notifications are process constants; only the matching item is observed.
        unsafe {
            let player = AVPlayer::playerWithURL(url, owner.mtm);
            let item = player.currentItem()?;
            let interruption = AVAudioSessionInterruptionNotification?;
            let interruption_key = AVAudioSessionInterruptionTypeKey?;
            let route = AVAudioSessionRouteChangeNotification?;
            let route_key = AVAudioSessionRouteChangeReasonKey?;
            let reset = AVAudioSessionMediaServicesWereResetNotification?;
            let mut observers = Vec::new();
            let mut observe =
                |name: &NSNotificationName,
                 object: Option<&AnyObject>,
                 action: Signal,
                 filter: Option<(&'static NSString, usize)>| {
                    let id = owner.id;
                    let generation = owner.generation.get();
                    let block = RcBlock::new(move |note: NonNull<NSNotification>| {
                        if let Some((key, expected)) = filter {
                            let value = note
                                .as_ref()
                                .userInfo()
                                .and_then(|info| info.objectForKey(key));
                            if value
                                .as_ref()
                                .and_then(|n| n.downcast_ref::<NSNumber>())
                                .map(|n| n.unsignedIntegerValue())
                                != Some(expected)
                            {
                                return;
                            }
                        }
                        DispatchQueue::main().exec_async(move || signal(id, generation, action));
                    });
                    observers.push(
                        NSNotificationCenter::defaultCenter()
                            .addObserverForName_object_queue_usingBlock(
                                Some(name),
                                object,
                                None,
                                &block,
                            ),
                    );
                };
            observe(
                AVPlayerItemDidPlayToEndTimeNotification,
                Some(&item),
                Signal::End,
                None,
            );
            observe(
                AVPlayerItemFailedToPlayToEndTimeNotification,
                Some(&item),
                Signal::Fail,
                None,
            );
            observe(
                AVPlayerItemTimeJumpedNotification,
                Some(&item),
                Signal::Jump,
                None,
            );
            observe(
                UIApplicationWillResignActiveNotification,
                None,
                Signal::Pause,
                None,
            );
            observe(
                interruption,
                None,
                Signal::Pause,
                Some((interruption_key, AVAudioSessionInterruptionType::Began.0)),
            );
            observe(
                route,
                None,
                Signal::Pause,
                Some((
                    route_key,
                    AVAudioSessionRouteChangeReason::OldDeviceUnavailable.0,
                )),
            );
            observe(reset, None, Signal::Fail, None);
            Some(Self {
                player,
                observers,
                active: false,
                completed: false,
                scheduled: false,
            })
        }
    }

    fn activate(&mut self) -> bool {
        if ACTIVE.get() == 0
            // SAFETY: Leave the system audio category and route unchanged.
            && unsafe { AVAudioSession::sharedInstance().setActive_error(true) }.is_err()
        {
            return false;
        }
        ACTIVE.set(ACTIVE.get() + 1);
        self.active = true;
        true
    }

    fn pause(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        ACTIVE.set(ACTIVE.get() - 1);
        // SAFETY: Only the last foreground player relinquishes the shared session.
        unsafe {
            self.player.pause();
            if ACTIVE.get() == 0 {
                let _ = AVAudioSession::sharedInstance().setActive_withOptions_error(
                    false,
                    AVAudioSessionSetActiveOptions::NotifyOthersOnDeactivation,
                );
            }
        }
    }

    fn seek_if_ready(&self, owner: &Player) -> bool {
        let Some(position) = owner.seek.get() else {
            return false;
        };
        // SAFETY: The item is ready and the requested time uses a positive millisecond scale.
        unsafe {
            let Some(item) = self.player.currentItem() else {
                return false;
            };
            if item.status() != AVPlayerItemStatus::ReadyToPlay {
                return false;
            }
            owner.seek.set(None);
            let duration =
                Duration::try_from_secs_f64(item.duration().seconds()).unwrap_or(Duration::MAX);
            let ms = i64::try_from(position.min(duration).as_millis()).unwrap_or(i64::MAX);
            self.player.seekToTime(CMTime::new(ms, 1000));
        }
        true
    }

    fn schedule(&mut self, owner: &Player) {
        if self.scheduled {
            return;
        }
        let id = owner.id;
        let generation = owner.generation.get();
        let time = DispatchTime::try_from(Duration::from_millis(250)).unwrap_or(DispatchTime::NOW);
        self.scheduled = DispatchQueue::main()
            .after(time, move || signal(id, generation, Signal::Tick))
            .is_ok();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for observer in self.observers.drain(..) {
            // SAFETY: Each token belongs to this notification center and is removed once.
            unsafe { NSNotificationCenter::defaultCenter().removeObserver((*observer).as_ref()) };
        }
        self.pause();
    }
}
