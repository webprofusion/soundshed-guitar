//! A tone sharing job (publish, save a pack, save the profile) written in a straight line: each
//! step awaits the server's or the engine's reply, or the user's answer. `AppState::poll_sharing`
//! carries out what a job asks for and hands it the reply, so a job never sends anything itself
//! and a test can play the server.

use crate::i18n::{tr, tr_args};
use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};

/// One request to the tone sharing API; `path` is below its base address.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiCall {
    pub method: &'static str,
    pub path: String,
    pub content_type: String,
    pub body: Vec<u8>,
}

impl ApiCall {
    pub fn get(path: impl Into<String>) -> Self {
        Self::bare("GET", path)
    }

    /// A request with no body.
    pub fn bare(method: &'static str, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            content_type: String::new(),
            body: Vec::new(),
        }
    }

    pub fn json(method: &'static str, path: impl Into<String>, body: &Value) -> Self {
        Self {
            method,
            path: path.into(),
            content_type: "application/json".to_string(),
            body: body.to_string().into_bytes(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiError {
    pub status: i64,
    pub code: String,
    pub message: String,
    pub details: Value,
}

/// The `data` of a reply, or why there is none. Replies are `{ok, data, error}`.
pub fn read_api_reply(status: i64, transport_error: &str, body: &str) -> Result<Value, ApiError> {
    let reply: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let refused = reply.get("ok").and_then(Value::as_bool) == Some(false);

    if (200..300).contains(&status) && !refused {
        return Ok(match reply.get("data") {
            Some(data) => data.clone(),
            None => reply,
        });
    }

    let error = &reply["error"];
    let message = error["message"].as_str().unwrap_or("").to_string();
    Err(ApiError {
        status,
        code: error["code"].as_str().unwrap_or("").to_string(),
        message: if !message.is_empty() {
            message
        } else if !transport_error.is_empty() {
            transport_error.to_string()
        } else if status == 0 {
            tr("toneSharing.couldNotReachSoundshedCheck").to_string()
        } else {
            tr_args("common.http", &[("status", &status)])
        },
        details: error["details"].clone(),
    })
}

/// What a job waits for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Api(ApiCall),
    /// The preset's public and private archives, as last saved.
    Archives(String),
    /// A preset in full, as last saved.
    Preset(String),
    Confirm {
        title: String,
        message: String,
        ok: String,
    },
    /// The Share Preset Terms dialog.
    Terms,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Api(Result<Value, ApiError>),
    Archives(Result<(Vec<u8>, Vec<u8>), String>),
    Preset(Option<super::SavedPreset>),
    Answer(bool),
}

/// What a job reports as it goes, without waiting.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Status(String),
    /// The terms are accepted: the local copy of that (`toneSharing.publishConsent`).
    Consent(Value),
    /// The pack now has this id, so saving again updates it.
    PackId(String),
    /// The item or pack the moderators' window is open on, as the server has it.
    AdminRecord(Value),
    /// This preset now is this item of the user's.
    Uploaded {
        preset_id: String,
        item: super::MyItem,
    },
}

#[derive(Default)]
struct Shared {
    ask: Option<Ask>,
    reply: Option<Reply>,
    notes: Vec<Note>,
}

/// A job's side of the conversation.
#[derive(Clone, Default)]
pub struct Io(Arc<Mutex<Shared>>);

impl Io {
    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn note(&self, note: Note) {
        self.shared().notes.push(note);
    }

    pub fn status(&self, text: impl Into<String>) {
        self.note(Note::Status(text.into()));
    }

    async fn ask(&self, ask: Ask) -> Reply {
        self.shared().ask = Some(ask);
        std::future::poll_fn(|_| match self.shared().reply.take() {
            Some(reply) => Poll::Ready(reply),
            None => Poll::Pending,
        })
        .await
    }

    pub async fn api(&self, call: ApiCall) -> Result<Value, ApiError> {
        match self.ask(Ask::Api(call)).await {
            Reply::Api(result) => result,
            _ => Err(ApiError::default()),
        }
    }

    pub async fn confirm(&self, title: &str, message: String, ok: &str) -> bool {
        let ask = Ask::Confirm {
            title: title.to_string(),
            message,
            ok: ok.to_string(),
        };
        self.ask(ask).await == Reply::Answer(true)
    }

    pub async fn terms(&self) -> bool {
        self.ask(Ask::Terms).await == Reply::Answer(true)
    }

    pub async fn preset(&self, id: &str) -> Option<super::SavedPreset> {
        match self.ask(Ask::Preset(id.to_string())).await {
            Reply::Preset(preset) => preset,
            _ => None,
        }
    }

    pub async fn archives(&self, id: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
        match self.ask(Ask::Archives(id.to_string())).await {
            Reply::Archives(result) => result,
            _ => Err(tr("app.anErrorOccurred").to_string()),
        }
    }

    /// Uploads bytes as an asset of the given kind and returns its id.
    pub async fn upload(&self, kind: &str, mime: &str, bytes: Vec<u8>) -> Result<String, String> {
        let missing = |key: &str| tr(key).to_string();
        let init = json!({ "kind": kind, "mimeType": mime, "byteSize": bytes.len() });
        let init = self
            .api(ApiCall::json("POST", "/uploads/init", &init))
            .await
            .map_err(|e| e.message)?;
        let upload_id = init["uploadId"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| missing("toneSharing.uploadInitReturnedNoUploadid"))?;
        let put = ApiCall {
            method: "PUT",
            path: format!("/uploads/{upload_id}"),
            content_type: mime.to_string(),
            body: bytes,
        };
        self.api(put).await.map_err(|e| e.message)?;
        let done = json!({ "uploadId": upload_id });
        let done = self
            .api(ApiCall::json("POST", "/uploads/complete", &done))
            .await
            .map_err(|e| e.message)?;
        done["assetId"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(String::from)
            .ok_or_else(|| missing("toneSharing.uploadCompleteReturnedNoAssetid"))
    }
}

/// A job under way.
pub struct Flow<T> {
    job: Pin<Box<dyn Future<Output = T> + Send>>,
    io: Io,
}

impl<T> Flow<T> {
    pub fn new<F: Future<Output = T> + Send + 'static>(start: impl FnOnce(Io) -> F) -> Self {
        let io = Io::default();
        Self {
            job: Box::pin(start(io.clone())),
            io,
        }
    }

    pub fn reply(&self, reply: Reply) {
        self.io.shared().reply = Some(reply);
    }

    /// Runs the job on until it needs something (`Err`, None while it still waits) or ends.
    pub fn step(&mut self) -> Result<T, Option<Ask>> {
        match self.job.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(result) => Ok(result),
            Poll::Pending => Err(self.io.shared().ask.take()),
        }
    }

    pub fn take_notes(&self) -> Vec<Note> {
        std::mem::take(&mut self.io.shared().notes)
    }
}
