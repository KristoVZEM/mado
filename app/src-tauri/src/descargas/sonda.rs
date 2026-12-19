//! ¿Responde internet? Una consulta mínima a AniList, como `sondaRed.ts`, como mucho una vez por minuto.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri_plugin_http::reqwest;

const URL: &str = "https://graphql.anilist.co";
const CADA: Duration = Duration::from_secs(60);

pub struct Sonda {
    pub(super) ultima: Mutex<Option<(Instant, bool)>>,
}

impl Sonda {
    pub fn nueva() -> Sonda {
        Sonda { ultima: Mutex::new(None) }
    }

    pub async fn responde(&self, cliente: &reqwest::Client) -> bool {
        if let Some((cuando, r)) = *self.ultima.lock().unwrap() && cuando.elapsed() < CADA {
            return r;
        }
        let r = cliente
            .post(URL)
            .header("content-type", "application/json")
            .body(r#"{"query":"{ __typename }"}"#)
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .is_ok();
        *self.ultima.lock().unwrap() = Some((Instant::now(), r));
        r
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn recuerda_la_respuesta_un_minuto() {
        let s = Sonda::nueva();
        *s.ultima.lock().unwrap() = Some((Instant::now(), true));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let c = reqwest::Client::new();
        assert!(rt.block_on(s.responde(&c)), "dentro del minuto no pregunta: devuelve lo guardado");
    }
}
