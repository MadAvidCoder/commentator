use bytes::Bytes;

use anyhow::Result;
use clap::ValueEnum;
use reqwest::Client;

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Character {
    Sports,
    Nature,
}

pub struct AudioGen {
    client: Client,
    mode: Character,
}
impl AudioGen {
    pub fn new(ch: Character) -> Self {
        Self {
            client: Client::new(),
            mode: ch,
        }
    }

    pub async fn generate(&self, input: &str) -> Result<Bytes> {
        match self.mode {
            Character::Nature => self.generate_nature(input).await,
            Character::Sports => self.generate_sports(input).await,
        }
    }

    async fn generate_sports(&self, input: &str) -> Result<Bytes> {
        let response = self
            .client
            .post("http://localhost:8880/v1/audio/speech")
            .json(&serde_json::json!({
                "model": "kokoro",
                "input": input,
                "voice": "af_bella(3)+bm_george(2)+am_fenrir(1)",
                "response_format": "wav",
                "speed": 1.3,
            }))
            .send()
            .await?
            .error_for_status()?;
        Ok(response.bytes().await?)
    }

    async fn generate_nature(&self, input: &str) -> Result<Bytes> {
        let response = self
            .client
            .post("http://localhost:8880/v1/audio/speech")
            .json(&serde_json::json!({
                "model": "kokoro",
                "input": input,
                "voice": "bm_george",
                "response_format": "wav",
                "speed": 0.89,
            }))
            .send()
            .await?
            .error_for_status()?;
        Ok(response.bytes().await?)
    }
}
