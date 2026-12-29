use std::collections::HashMap;

use zotaka_protocol::{PageError, SessionOp, SessionReply};

use crate::importmap::ImportMap;

pub const MAX_FETCH_REQUESTS: usize = 32;
pub const MAX_MODULES: usize = 32;

pub struct FetchedResource {
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub enum FetchOutcome {
    Ready(FetchedResource),
    Pending(u64),
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct SessionBridge {
    data: *mut (),
    function: SessionCall,
}

pub type SessionCall = unsafe fn(*mut (), SessionOp) -> SessionReply;

impl SessionBridge {
    pub fn new<F>(session: &mut F) -> Self
    where
        F: FnMut(SessionOp) -> SessionReply,
    {
        Self {
            data: session as *mut F as *mut (),
            function: call_session::<F>,
        }
    }

    pub fn invoke(&self, op: SessionOp) -> SessionReply {
        unsafe { (self.function)(self.data, op) }
    }
}

unsafe fn call_session<F>(data: *mut (), op: SessionOp) -> SessionReply
where
    F: FnMut(SessionOp) -> SessionReply,
{
    let session = unsafe { &mut *(data as *mut F) };
    session(op)
}

#[derive(Clone, Copy)]
pub struct FetchBridge {
    data: *mut (),
    function: FetchCall,
}

pub type FetchCall = unsafe fn(*mut (), &str, &[(String, String)], &str, bool) -> FetchOutcome;

impl FetchBridge {
    pub fn new<F>(fetch: &mut F) -> Self
    where
        F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
    {
        Self {
            data: fetch as *mut F as *mut (),
            function: call_fetch::<F>,
        }
    }

    pub fn invoke(
        &self,
        url: &str,
        headers: &[(String, String)],
        kind: &str,
        defer: bool,
    ) -> FetchOutcome {
        unsafe { (self.function)(self.data, url, headers, kind, defer) }
    }
}

unsafe fn call_fetch<F>(
    data: *mut (),
    url: &str,
    headers: &[(String, String)],
    kind: &str,
    defer: bool,
) -> FetchOutcome
where
    F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
{
    let fetch = unsafe { &mut *(data as *mut F) };
    fetch(url, headers, kind, defer)
}

#[derive(Default)]
pub struct LoaderState {
    pub modules: HashMap<String, v8::Global<v8::Module>>,
    pub module_hashes: HashMap<i32, String>,
    pub module_meta: HashMap<String, String>,
    pub import_map: ImportMap,
    pub module_attempts: usize,
    pub module_failures: HashMap<String, PageError>,
}
