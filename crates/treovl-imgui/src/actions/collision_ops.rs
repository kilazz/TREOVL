//! Collision / proxy overlay commands.
use crate::state::*;

impl App {
    pub(crate) fn handle_collision_action(&mut self, action: GuiAction) {
        match action {
            GuiAction::LoadCollision { path } => match std::fs::read(&path) {
                Ok(bytes) => {
                    if let Some(s) = self.scene.as_mut() {
                        let count = s.load_collision(&bytes);
                        if count == 0 {
                            self.log("[!] No collision boxes found in chunk");
                        } else {
                            self.log(format!("[+] Loaded {count} collision/proxy boxes"));
                        }
                    }
                }
                Err(e) => self.log(format!("[!] Cannot read collision chunk: {e}")),
            },
            GuiAction::ToggleCollision => {
                if let Some(s) = self.scene.as_mut() {
                    if s.collision_count() == 0 {
                        self.log("[!] No collision data loaded — use 'Load chunk...'");
                        return;
                    }
                    let visible = !s.collision_visible();
                    s.set_collision_visible(visible);
                    self.log(format!(
                        "[*] Collision display {}",
                        if visible { "on" } else { "off" }
                    ));
                }
            }
            GuiAction::ClearCollision => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_collision();
                }
                self.log("[*] Collision overlay cleared");
            }
            _ => unreachable!("non-collision action in collision handler"),
        }
    }
}
