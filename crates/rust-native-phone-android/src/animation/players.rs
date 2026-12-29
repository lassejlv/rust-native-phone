use std::collections::HashMap;

use rust_native_phone_core::{
    Node, NodeId,
    playback::{Frame, Playback},
};

struct Player {
    parent: NodeId,
    key: String,
    playback: Playback,
}

#[derive(Default)]
pub(crate) struct Players {
    active: HashMap<NodeId, Player>,
    exits: HashMap<NodeId, Player>,
}

impl Players {
    pub(crate) fn set(&mut self, id: NodeId, node: &Node, created: bool) {
        let Some(&settings) = node.common.motion.as_deref() else {
            self.remove(id);
            return;
        };
        if !created && let Some(player) = self.active.get_mut(&id) {
            player.playback.update(settings);
            return;
        }
        let mut playback = Playback::new(settings);
        if !node.key.is_empty()
            && let Some(old) = self.exits.iter().find_map(|(id, player)| {
                (player.parent == node.parent && player.key == node.key).then_some(*id)
            })
            && let Some(previous) = self.exits.remove(&old)
        {
            playback.resume_from(&previous.playback);
        }
        self.active.insert(
            id,
            Player {
                parent: node.parent,
                key: node.key.clone(),
                playback,
            },
        );
    }

    pub(crate) fn remove(&mut self, id: NodeId) {
        self.active.remove(&id);
    }

    pub(crate) fn exit(&mut self, id: NodeId) -> bool {
        let Some(mut player) = self.active.remove(&id) else {
            return false;
        };
        player.playback.exit();
        self.exits.insert(id, player);
        true
    }

    pub(crate) fn frame(
        &mut self,
        id: NodeId,
        seconds: f64,
        down: bool,
        reduced: bool,
        layout: Option<[[f64; 4]; 2]>,
    ) -> Option<Frame> {
        let player = self
            .active
            .get_mut(&id)
            .or_else(|| self.exits.get_mut(&id))?;
        if let Some([before, after]) = layout {
            player.playback.layout(before, after);
        }
        let frame = player.playback.frame(seconds, down, reduced);
        if !frame.running {
            self.exits.remove(&id);
        }
        Some(frame)
    }
}
