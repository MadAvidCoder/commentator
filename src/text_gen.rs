use std::any::Any;

use crate::audio_gen::Character;
use anyhow::Result;
use reqwest::Client;

pub struct AIGen {
    client: Client,
    mode: Character,
}

impl AIGen {
    pub fn new(ch: Character) -> Self {
        AIGen {
            client: Client::new(),
            mode: ch,
        }
    }

    pub async fn generate(&self, text: &str) -> Result<String> {
        Ok(self
            .client
            .get("http://commentate.madavidcoder.hackclub.app/generate_commentary")
            .query(&[
                ("event", text),
                (
                    "mode",
                    match self.mode {
                        Character::Sports => "sports",
                        Character::Nature => "nature",
                    },
                ),
            ])
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?)
    }
}
