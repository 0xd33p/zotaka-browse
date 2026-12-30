use zotaka_protocol::{
    ErrorCode, FindMatch, FindParams, FindResult, ProtocolError, Request, Response,
    SnapshotOptions, WorkerRequest, WorkerResponse,
};

use crate::daemon::delta::record_observation;
use crate::daemon::{Daemon, lock_session, parse_params};

const DEFAULT_MAX: u32 = 20;
const MAX_MATCHES: u32 = 100;
const DEFAULT_CONTEXT: u32 = 2;
const MAX_CONTEXT: u32 = 10;

struct NodeLine {
    reference: String,
    role: String,
    name: String,
}

impl Daemon {
    pub fn handle_find(&self, request: Request) -> Response {
        let session_context = request.session.clone();
        let params: FindParams = match parse_params(&request.params, "find") {
            Ok(params) => params,
            Err(error) => {
                return Response::failure(error.with_context(session_context.as_deref(), 0));
            }
        };
        let criteria = match validate(&params) {
            Ok(criteria) => criteria,
            Err(message) => {
                return Response::failure(
                    ProtocolError::new(ErrorCode::MalformedRequest, message)
                        .with_context(session_context.as_deref(), 0),
                );
            }
        };
        let Some(session_id) = request.session else {
            return Response::failure(ProtocolError::new(
                ErrorCode::MalformedRequest,
                "find requires a session id",
            ));
        };
        let Some(session_arc) = self.session_arc(&session_id) else {
            return Response::failure(
                ProtocolError::new(
                    ErrorCode::NotFound,
                    format!("unknown session: {session_id}"),
                )
                .session(session_id),
            );
        };
        let mut session = lock_session(&session_arc);
        session.touch();
        let generation_before = session.generation;
        let worker_request = WorkerRequest::Snapshot {
            options: SnapshotOptions::default(),
        };
        let response = self.worker_call(&session_id, &mut session, &worker_request);
        let (url, title, generation, tree, revision) = match response {
            Ok(WorkerResponse::Snapshot {
                url,
                title,
                generation,
                text: _,
                tree,
                next_ref,
                truncated: _,
                estimated_tokens: _,
                incomplete: _,
                page_errors: _,
                console,
            }) => {
                session.url = url.clone();
                session.title = title.clone();
                session.generation = generation;
                session.ref_floor = session.ref_floor.max(next_ref);
                let at_ms = session.origin_ms();
                let mut console_events = session
                    .diagnostics
                    .record_console(generation, &console, at_ms);
                session.pending_events.append(&mut console_events);
                let delta =
                    record_observation(&mut session, &tree, generation, &url, &title, false);
                (url, title, generation, tree, delta.revision)
            }
            Ok(other) => {
                return Response::failure(
                    ProtocolError::new(
                        ErrorCode::Internal,
                        format!("unexpected worker response: {other:?}"),
                    )
                    .with_context(Some(&session_id), generation_before),
                );
            }
            Err(error) => return Response::failure(error),
        };
        let lines: Vec<&str> = tree
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let (matches, truncated) = search(&lines, &criteria);
        Response::success(&FindResult {
            session: session_id,
            url,
            title,
            generation,
            revision,
            matches,
            truncated,
        })
    }
}

struct Criteria {
    query: Option<String>,
    role: Option<String>,
    max: u32,
    context: u32,
}

fn validate(params: &FindParams) -> Result<Criteria, String> {
    if params
        .query
        .as_deref()
        .is_some_and(|query| query.trim().is_empty())
    {
        return Err("find query must not be empty".to_owned());
    }
    if params
        .role
        .as_deref()
        .is_some_and(|role| role.trim().is_empty())
    {
        return Err("find role must not be empty".to_owned());
    }
    let query = params
        .query
        .as_deref()
        .map(|query| query.trim().to_lowercase());
    let role = params.role.as_deref().map(|role| role.trim().to_owned());
    if query.is_none() && role.is_none() {
        return Err("find requires query or role".to_owned());
    }
    if let Some(role_name) = &role
        && !zotaka_protocol::is_known_role(role_name)
    {
        return Err(format!("unknown role: {role_name}"));
    }
    let max = params.max.unwrap_or(DEFAULT_MAX);
    if max == 0 || max > MAX_MATCHES {
        return Err(format!("find max must be between 1 and {MAX_MATCHES}"));
    }
    let context = params.context.unwrap_or(DEFAULT_CONTEXT);
    if context > MAX_CONTEXT {
        return Err(format!("find context must be at most {MAX_CONTEXT}"));
    }
    Ok(Criteria {
        query,
        role,
        max,
        context,
    })
}

fn search(lines: &[&str], criteria: &Criteria) -> (Vec<FindMatch>, bool) {
    let mut matches = Vec::new();
    let mut truncated = false;
    for (index, line) in lines.iter().enumerate() {
        let Some(node) = parse_node_line(line) else {
            continue;
        };
        if let Some(role) = &criteria.role
            && &node.role != role
        {
            continue;
        }
        if let Some(query) = &criteria.query {
            let role_matches = node.role.to_lowercase().contains(query);
            let name_matches = node.name.to_lowercase().contains(query);
            if !role_matches && !name_matches {
                continue;
            }
        }
        if matches.len() >= criteria.max as usize {
            truncated = true;
            break;
        }
        let start = index.saturating_sub(criteria.context as usize);
        let end = (index + criteria.context as usize + 1).min(lines.len());
        let context: Vec<String> = (start..end)
            .filter(|position| *position != index)
            .map(|position| lines[position].to_owned())
            .collect();
        matches.push(FindMatch {
            reference: node.reference,
            role: node.role,
            name: node.name,
            line: (*line).to_owned(),
            context,
        });
    }
    (matches, truncated)
}

fn parse_node_line(line: &str) -> Option<NodeLine> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("- ")?;
    let reference = extract_ref(rest)?;
    let role_end = rest.find(' ').unwrap_or(rest.len());
    let role = rest[..role_end].to_owned();
    let name = parse_name(&rest[role_end..]);
    Some(NodeLine {
        reference,
        role,
        name,
    })
}

fn extract_ref(rest: &str) -> Option<String> {
    let start = rest.find("[ref=")? + 5;
    let tail = &rest[start..];
    let end = tail.find(']')?;
    let token = &tail[..end];
    (!token.is_empty()).then(|| token.to_owned())
}

fn parse_name(after_role: &str) -> String {
    let trimmed = after_role.trim_start();
    let Some(rest) = trimmed.strip_prefix('"') else {
        return String::new();
    };
    let mut name = String::new();
    let mut chars = rest.chars();
    while let Some(character) = chars.next() {
        match character {
            '\\' => {
                if let Some(escaped) = chars.next() {
                    name.push(escaped);
                }
            }
            '"' => break,
            other => name.push(other),
        }
    }
    name
}
