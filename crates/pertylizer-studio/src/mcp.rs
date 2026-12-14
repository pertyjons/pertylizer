//! Native V2 parameter tools served over MCP stdio by the Studio process.

use crate::{document::Error, song::Song};
use pert_ui::{Capacity, Mailbox, Runtime, RuntimeError, SendError, UiSender};
use rmcp::{RoleServer, service::RequestContext};
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Implementation, ServerCapabilities, ServerInfo},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
use synth_project_v2::identity::NodeId;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Project {}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Node {
    /// Open document token returned by v2_project.
    document: String,
    /// Stable node ID as an unsigned decimal string.
    node: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Field {
    document: String,
    node: String,
    /// Field path returned by v2_parameters.
    path: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Write {
    document: String,
    node: String,
    path: String,
    /// Instance-qualified revision returned by the preceding read.
    expected_revision: String,
    /// One complete JSON value in native serialized units. Preserve the numeric token exactly.
    native_json: String,
}

enum Operation {
    Project,
    List(Node),
    Read(Field),
    Write(Write),
}

fn node_id(text: &str) -> Result<NodeId, Error> {
    let id = text.parse::<u64>()?;
    if id.to_string() != text {
        return Err("Node ID must be a canonical unsigned decimal string".into());
    }
    Ok(id.try_into()?)
}

struct Request {
    cancellation: CancellationToken,
    op: Operation,
    reply: oneshot::Sender<Result<Value, String>>,
}

impl Operation {
    fn run(self, session: &OpenDocument) -> Result<Value, Error> {
        let before = session.owner.borrow().core.snapshot().revision();
        let token = before.instance().to_string();
        let document = match &self {
            Self::Project => None,
            Self::List(args) => Some(&args.document),
            Self::Read(args) => Some(&args.document),
            Self::Write(args) => Some(&args.document),
        };
        if document.is_some_and(|document| document != &token) {
            return Err("The requested document is no longer open".into());
        }
        let mut result = match self {
            Self::Project => {
                let nodes: Vec<_> = session.owner.borrow().parameter_nodes()?.into_iter().map(|(graph,node,variant)| {
                    json!({"graph":graph.as_u64().to_string(),"node":node.as_u64().to_string(),"variant":variant})
                }).collect();
                json!({"nodes":nodes})
            }
            Self::List(args) => {
                json!({"fields":session.owner.borrow().parameters(node_id(&args.node)?)?})
            }
            Self::Read(args) => {
                json!({"field":session.owner.borrow().read_field(node_id(&args.node)?, &args.path)?})
            }
            Self::Write(args) => json!({"field":session.write(args)?}),
        };
        result["document"] = json!(token);
        result["revision"] = json!(
            session
                .owner
                .borrow()
                .core
                .snapshot()
                .revision()
                .to_string()
        );
        Ok(result)
    }
}

#[derive(Clone)]
struct Server {
    sender: UiSender<Request>,
    tools: ToolRouter<Self>,
}

impl Server {
    async fn call(&self, op: Operation, context: RequestContext<RoleServer>) -> CallToolResult {
        let (reply, receive) = oneshot::channel();
        let result = match self.sender.send(Request {
            op,
            reply,
            cancellation: context.ct.clone(),
        }) {
            Ok(()) => match context.ct.run_until_cancelled(receive).await {
                None => Err("MCP request cancelled".into()),
                Some(result) => {
                    result.unwrap_or_else(|_| Err("Studio closed before delivery".into()))
                }
            },
            Err(SendError::Full(_)) => Err("Studio V2 request queue is full".into()),
            Err(SendError::Closed(_)) => Err("Studio V2 endpoint is closed".into()),
        };
        match result {
            Ok(value) => CallToolResult::structured(value),
            Err(message) => CallToolResult::structured_error(json!({"message":message})),
        }
    }
}

#[tool_router]
impl Server {
    #[tool(
        description = "Discover the open native V2 document, its current revision and all parameter node IDs."
    )]
    async fn v2_project(
        &self,
        Parameters(_args): Parameters<Project>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.call(Operation::Project, context).await
    }
    #[tool(
        description = "List this node's static or program-declared fields, native values, units and available range metadata."
    )]
    async fn v2_parameters(
        &self,
        Parameters(args): Parameters<Node>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.call(Operation::List(args), context).await
    }
    #[tool(
        description = "Read one V2 field in native units, including its parameter metadata and current revision."
    )]
    async fn v2_read_parameter(
        &self,
        Parameters(args): Parameters<Field>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.call(Operation::Read(args), context).await
    }
    #[tool(
        description = "Set one V2 field in native serialized units at the expected revision; returns the committed value."
    )]
    async fn v2_write_parameter(
        &self,
        Parameters(args): Parameters<Write>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.call(Operation::Write(args), context).await
    }
}

#[tool_handler(router = self.tools)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("pertylizer-studio-v2", env!("CARGO_PKG_VERSION")),
        )
    }
}

type CurrentDocument = Rc<RefCell<std::rc::Weak<OpenDocument>>>;

/// Swapping a document changes the handler used by the single MCP transport.
pub(crate) struct Endpoint {
    current: CurrentDocument,
    // Dropping it closes the queue, so a later request fails at once.
    _requests: Mailbox<Request>,
}

const QUEUE_CAPACITY: usize = 32;

impl Endpoint {
    fn channel(ui: &mut Runtime) -> Result<(Rc<Self>, Server), RuntimeError> {
        let current: CurrentDocument = Rc::default();
        let target = current.clone();
        // A sent request wakes the application and is delivered even while
        // every native window is hidden; an empty queue schedules no wake.
        let requests = ui.mailbox(
            Capacity::new(QUEUE_CAPACITY)?,
            move |_: &mut Runtime, request: Request| {
                if request.reply.is_closed() || request.cancellation.is_cancelled() {
                    return Ok(());
                }
                let result = match target.borrow().upgrade() {
                    Some(session) => request.op.run(&session).map_err(|error| error.to_string()),
                    None => Err("No document is open".into()),
                };
                // A caller may have cancelled during the synchronous UI operation.
                let _cancelled = request.reply.send(result);
                Ok(())
            },
        )?;
        let server = Server {
            sender: requests.sender(),
            tools: Server::tool_router(),
        };
        Ok((
            Rc::new(Self {
                current,
                _requests: requests,
            }),
            server,
        ))
    }
    pub fn start(ui: &mut Runtime) -> Result<Rc<Self>, RuntimeError> {
        let (endpoint, server) = Self::channel(ui)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(pert_ui::ApplicationError::new)?;
        std::thread::Builder::new()
            .name("studio-v2-mcp".into())
            .spawn(move || {
                let result = runtime.block_on(async {
                    let service = server.serve(rmcp::transport::stdio()).await?;
                    service.waiting().await?;
                    Ok::<_, Error>(())
                });
                if let Err(error) = result {
                    eprintln!("Studio V2 MCP: {error}");
                }
            })
            .map_err(pert_ui::ApplicationError::new)?;
        Ok(endpoint)
    }

    pub fn attach(&self, session: &Rc<OpenDocument>) {
        self.current.replace(Rc::downgrade(session));
    }
}

/// The open document. Its controls follow every edit through the document
/// itself. Reopening replaces this association atomically.
pub(crate) struct OpenDocument {
    owner: Rc<RefCell<Song>>,
}

impl OpenDocument {
    pub fn new(owner: Rc<RefCell<Song>>) -> Rc<Self> {
        Rc::new(Self { owner })
    }

    fn write(&self, args: Write) -> Result<Value, Error> {
        let node = node_id(&args.node)?;
        let mut song = self.owner.borrow_mut();
        let before = song.core.snapshot().revision();
        song.write_field_json(
            args.expected_revision.parse()?,
            node,
            &args.path,
            &args.native_json,
        )?;
        let after = song.core.snapshot().revision();
        let field = song.read_field(node, &args.path);
        drop(song);
        if after == before {
            return field;
        }
        // Both the canonical readback and a control can refuse the change. No
        // fallible step after these can leave a committed edit.
        match field.and_then(|field| {
            crate::song::follow_node(&self.owner, node)?;
            Ok(field)
        }) {
            Ok(field) => Ok(field),
            Err(error) => {
                crate::song::restore(&mut self.owner.borrow_mut(), after).map_err(|restore| {
                    format!(
                        "Edit failed ({error}) and restoring the document also failed ({restore})"
                    )
                })?;
                // The document is whole again, so a control that still
                // refuses is only reported.
                let shown = match crate::song::follow_node(&self.owner, node) {
                    Ok(()) => String::new(),
                    Err(view) => format!(" A control could not follow: {view}"),
                };
                Err(
                    format!("Studio restored the document after the edit failed: {error}.{shown}")
                        .into(),
                )
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn write_for_test(
    owner: Rc<RefCell<Song>>,
    node: NodeId,
    path: &str,
    value: &str,
) -> Result<Value, Error> {
    let revision = owner.borrow().core.snapshot().revision();
    Operation::Write(Write {
        document: revision.instance().to_string(),
        expected_revision: revision.to_string(),
        node: node.as_u64().to_string(),
        path: path.into(),
        native_json: value.into(),
    })
    .run(&OpenDocument::new(owner))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::{KeyCode, SemanticValue, Viewport, testing::Driver};

    fn call(
        ui: &mut Runtime,
        server: &Server,
        op: Operation,
    ) -> Result<Result<Value, String>, Error> {
        let (reply, mut receive) = oneshot::channel();
        // Sent from another thread, as the MCP transport does.
        let sender = server.sender.clone();
        std::thread::spawn(move || {
            sender
                .send(Request {
                    op,
                    reply,
                    cancellation: CancellationToken::new(),
                })
                .map_err(|e| format!("{e:?}"))
        })
        .join()
        .map_err(|_| "sender thread panicked")??;
        // The request is due at once; one pass at the same time delivers it.
        let now = ui.now();
        assert_eq!(
            pert_ui::testing::HostIntegration::service_deadline(ui),
            Some(now)
        );
        pert_ui::testing::HostIntegration::flush_windows(ui, now)?;
        let answer = receive.try_recv()?;
        // Delivered once: nothing stays queued and nothing schedules a wake.
        assert_eq!(
            pert_ui::testing::HostIntegration::service_deadline(ui),
            None
        );
        Ok(answer)
    }

    mod parameter_round_trip;
    #[test]
    fn wishlist_replace_root() -> Result<(), Error> {
        use pert_ui::prelude::*;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280., 820., 1.)?)?;
        let (endpoint, _server) = Endpoint::channel(&mut ui)?;
        let stale = ui.mount_tree(Label::new("Stale").key("old"))?;
        ui.unmount(&stale)?;
        let root = crate::app::mount_document(
            &mut ui,
            Song::connection_lab()?,
            None,
            Some(endpoint.clone()),
            "studio".into(),
        )?;
        let current = || endpoint.current.borrow().upgrade().ok_or("no document");
        let old = current()?;
        let roots = |ui: &Runtime| {
            ui.inspect()
                .components
                .iter()
                .filter(|c| c.parent.is_none())
                .count()
        };
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        let pin = ui.find_descendant(&root, "pin-instrument")?.ok_or("pin")?;
        ui.focus(&pin)?;
        let candidate = OpenDocument::new(Rc::new(RefCell::new(Song::connection_lab()?)));
        for incumbent in [&stale, &root] {
            let view = if incumbent == &root {
                Row::new([Label::new("A").key("a"), Label::new("B").key("a")]).key("studio")
            } else {
                Label::new("Next").key("next")
            };
            assert!(ui.replace_root(incumbent, view).is_err());
            assert_eq!(roots(&ui), 1);
            assert_eq!(ui.focused().as_ref(), Some(&pin));
            assert!(Rc::ptr_eq(&current()?, &old));
        }
        let next = ui.replace_root(&root, Label::new("Next").key("studio"))?;
        assert_eq!(roots(&ui), 1);
        assert!(ui.focused().is_none());
        assert_eq!(ui.key(&next)?, "studio");
        endpoint.attach(&candidate);
        assert!(Rc::ptr_eq(&current()?, &candidate));
        Ok(())
    }

    mod window_delivery;

    fn save_and_reopen(ui: &mut Runtime, root: &pert_ui::WidgetId) -> Result<(), Error> {
        // Drive File > Save, including its asynchronous directory listing.
        let open_menu = |ui: &mut Runtime, item: &str| -> Result<(), Error> {
            let mut driver = Driver::new(ui);
            for key in [KeyCode::F10, KeyCode::ArrowDown] {
                driver.key(key).map_err(|e| e.to_string())?;
            }
            driver.settle().map_err(|e| e.to_string())?;
            let menu = ui.focused().ok_or("File menu has no focus")?;
            let mut driver = Driver::new(ui);
            let row = driver
                .semantics(&menu)
                .map_err(|e| e.to_string())?
                .items
                .iter()
                .position(|row| row.name.as_deref() == Some(item))
                .ok_or_else(|| format!("Missing File menu item {item}"))?;
            driver.key(KeyCode::Home).map_err(|e| e.to_string())?;
            for _ in 0..row {
                driver.key(KeyCode::ArrowDown).map_err(|e| e.to_string())?;
            }
            driver.key(KeyCode::Enter).map_err(|e| e.to_string())?;
            driver.settle().map_err(|e| e.to_string())?;
            Ok(())
        };
        open_menu(ui, "Save…")?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            ui.flush(ui.now())?;
            let button = ui.find_descendant(root, "accept")?;
            if let Some(button) = button
                && !Driver::new(ui)
                    .semantics(&button)
                    .map_err(|e| e.to_string())?
                    .disabled
            {
                Driver::new(ui).click(&button).map_err(|e| e.to_string())?;
                Driver::new(ui).settle().map_err(|e| e.to_string())?;
                break;
            }
            if std::time::Instant::now() >= deadline {
                return Err("Save dialog did not offer a destination".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        open_menu(ui, "Open…")?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            ui.flush(ui.now())?;
            if let Some(entries) = ui.find_descendant(root, "entries")?
                && let Some(row) = ui.children(&entries)?.into_iter().next()
            {
                let mut driver = Driver::new(ui);
                driver.click(&row).map_err(|e| e.to_string())?;
                let accept = ui.find_descendant(root, "accept")?.ok_or("Open button")?;
                let mut driver = Driver::new(ui);
                if !driver
                    .semantics(&accept)
                    .map_err(|e| e.to_string())?
                    .disabled
                {
                    driver.click(&accept).map_err(|e| e.to_string())?;
                    driver.settle().map_err(|e| e.to_string())?;
                    break;
                }
            }
            if std::time::Instant::now() >= deadline {
                return Err("File picker did not list the saved archive".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Ok(())
    }

    #[test]
    fn studio_card_and_mcp_share_the_document_and_revision() -> Result<(), Error> {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let (endpoint, server) = Endpoint::channel(&mut ui)?;
        let tools = server.tools.list_all();
        assert_eq!(tools.len(), 4);
        for tool in tools {
            assert_eq!(
                tool.input_schema.get("additionalProperties"),
                Some(&Value::Bool(false)),
                "{}",
                tool.name
            );
        }
        let song = Song::connection_lab()?;
        let (_, node, _) = song
            .parameter_nodes()?
            .into_iter()
            .find(|(_, _, kind)| kind == "envelope")
            .ok_or("Fixture envelope")?;
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("envelope.ptz.zip");
        let root = crate::app::mount_document(
            &mut ui,
            song,
            Some(path.clone()),
            Some(endpoint.clone()),
            "studio".into(),
        )?;
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        let project = call(&mut ui, &server, Operation::Project)??;
        let token = project["document"].as_str().ok_or("Open token")?;
        let revision = project["revision"].as_str().ok_or("Revision")?.to_owned();
        let write = |revision: &str| {
            Operation::Write(Write {
                document: token.into(),
                node: node.as_u64().to_string(),
                path: "/attack".into(),
                expected_revision: revision.into(),
                native_json: "0.125".into(),
            })
        };
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let (reply, _receive) = oneshot::channel();
        server
            .sender
            .send(Request {
                op: write(&revision),
                cancellation: cancelled,
                reply,
            })
            .map_err(|e| format!("{e:?}"))?;
        let committed = call(&mut ui, &server, write(&revision))??;
        assert_eq!(committed["field"]["native_value"], 0.125);
        assert_ne!(committed["revision"], project["revision"]);
        assert!(call(&mut ui, &server, write(&revision))?.is_err());
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        let card = ui
            .find_descendant(&root, &format!("node-{}", node.as_u64()))?
            .ok_or("Envelope card")?;
        let attack = ui.find_descendant(&card, "attack")?.ok_or("Attack field")?;
        let attack = ui
            .find_descendant(&attack, "value")?
            .ok_or("Attack value")?;
        assert_eq!(
            Driver::new(&mut ui)
                .semantics(&attack)
                .map_err(|e| e.to_string())?
                .value,
            Some(SemanticValue::Text("0.125".into()))
        );
        // Give the lower envelope card the full canvas height at 1280 × 820.
        for key in ["toggle-keyboard", "toggle-note-history"] {
            let toggle = ui
                .find_descendant(&root, key)?
                .ok_or("Global tool toggle")?;
            Driver::new(&mut ui)
                .click(&toggle)
                .map_err(|e| e.to_string())?;
        }
        let mut driver = Driver::new(&mut ui);
        driver.settle().map_err(|e| e.to_string())?;
        driver.click(&attack).map_err(|e| e.to_string())?;
        driver.type_text("12.5").map_err(|e| e.to_string())?;
        driver.key(KeyCode::Enter).map_err(|e| e.to_string())?;
        driver.settle().map_err(|e| e.to_string())?;
        let read = call(
            &mut ui,
            &server,
            Operation::Read(Field {
                document: token.into(),
                node: node.as_u64().to_string(),
                path: "/attack".into(),
            }),
        )??;
        assert_eq!(read["field"]["native_value"], 12.5);
        assert_ne!(read["revision"], committed["revision"]);
        save_and_reopen(&mut ui, &root)?;
        let restored = call(&mut ui, &server, Operation::Project)??;
        let new_token = restored["document"].as_str().ok_or("New document token")?;
        assert_ne!(token, new_token);
        let read = |document: &str| {
            Operation::Read(Field {
                document: document.into(),
                node: node.as_u64().to_string(),
                path: "/attack".into(),
            })
        };
        assert!(call(&mut ui, &server, read(token))?.is_err());
        assert_eq!(
            call(&mut ui, &server, read(new_token))??["field"]["native_value"],
            12.5
        );
        Ok(())
    }
}
