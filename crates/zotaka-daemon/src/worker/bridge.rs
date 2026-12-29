use zotaka_protocol::{SessionOp, SessionReply};

pub struct FetchedSubresource {
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub enum BridgeCall {
    Fetch {
        url: String,
        headers: Vec<(String, String)>,
    },
    Session(SessionOp),
}

pub enum BridgeReply {
    Fetch(Result<FetchedSubresource, String>),
    Session(SessionReply),
}

pub type BridgeCallback<'a> = dyn FnMut(BridgeCall) -> BridgeReply + 'a;
