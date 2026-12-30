use zotaka_protocol::{MultipartPart, NavigationMethod, SessionOp, SessionReply};

pub struct FetchedSubresource {
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub enum FetchReply {
    Ready(FetchedSubresource),
    Pending,
    Failed(String),
}

pub enum BridgeCall {
    Fetch {
        request_id: u64,
        url: String,
        headers: Vec<(String, String)>,
        kind: String,
        defer: bool,
        method: NavigationMethod,
        body: Option<String>,
        content_type: Option<String>,
        parts: Vec<MultipartPart>,
    },
    Session(SessionOp),
}

pub enum BridgeReply {
    Fetch(FetchReply),
    Session(SessionReply),
}

pub type BridgeCallback<'a> = dyn FnMut(BridgeCall) -> BridgeReply + 'a;
