//! Talks to agents in the Model Context Protocol, one line for each message. Agents from before July 2026 introduce themselves
//! once, when they connect. Later ones do it with every request.
//!
//! <https://modelcontextprotocol.io/specification/2026-07-28>

use serde::Deserialize;
use serde_json::{Value, json};

use crate::agent_messages::AgentMessage;
use crate::agent_talk::AgentSettings;
use crate::failure::Failure;
use crate::settings::SettingsStore;
use crate::text::{tidy, with_capital};

const VERSION: &str = "2026-07-28";
/// The ones in which agents introduce themselves once.
const EARLIER_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const TOOL: &str = "speak";
/// Names come from the agents, and have to fit into the window.
const LONGEST_NAME: usize = 40;

// What the protocol calls the things that can be wrong with a request.
const NOT_JSON: i32 = -32_700;
const UNKNOWN_METHOD: i32 = -32_601;
const WRONG_PARAMETERS: i32 = -32_602;
const UNKNOWN_VERSION: i32 = -32_022;

/// One connection to an agent. `say` gets everything that the agent wants to tell the user.
pub struct AgentServer<Say> {
    settings: SettingsStore,
    say: Say,
    /// How the agent introduced itself when it connected.
    agent: Option<String>,
}

impl<Say: FnMut(AgentMessage) -> Result<(), Failure>> AgentServer<Say> {
    pub fn new(settings: SettingsStore, say: Say) -> Self {
        Self { settings, say, agent: None }
    }

    /// Returns what to send back. Some messages want no answer.
    pub fn answer(&mut self, line: &str) -> Option<String> {
        match serde_json::from_str(line) {
            // Agents of 2025-03-26 may send several at once.
            Ok(Value::Array(requests)) => {
                let answers: Vec<Value> = requests.iter().filter_map(|request| self.answer_one(request)).collect();
                (!answers.is_empty()).then(|| Value::Array(answers).to_string())
            }
            Ok(request) => self.answer_one(&request).map(|answer| answer.to_string()),
            Err(_) => {
                // A text can end in half an emoji, for example. The agent still waits for an answer to this request.
                let id = serde_json::from_str::<Identity>(line).map_or(Value::Null, |known| known.id);
                Some(json!({"jsonrpc": "2.0", "id": id, "error": refusal(NOT_JSON, "This is not JSON")}).to_string())
            }
        }
    }

    fn answer_one(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id")?;
        let (method, parameters) = (request["method"].as_str().unwrap_or_default(), &request["params"]);
        Some(match self.result(method, parameters) {
            Ok(mut result) => {
                // Earlier agents can refuse an answer with something in it that they don't know.
                if introduction(parameters, "protocolVersion").is_string() {
                    add_what_is_new(&mut result, method);
                }
                json!({"jsonrpc": "2.0", "id": id, "result": result})
            }
            Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
        })
    }

    fn result(&mut self, method: &str, parameters: &Value) -> Result<Value, Value> {
        check_version(parameters)?;
        // The user may change them at any time.
        let settings = self.settings.load().agents;
        match method {
            "initialize" => {
                self.agent = name(&parameters["clientInfo"]);
                let wanted = parameters["protocolVersion"].as_str();
                let version = EARLIER_VERSIONS.into_iter().find(|&version| Some(version) == wanted);
                let mut result = capabilities(&settings);
                result["protocolVersion"] = version.unwrap_or(EARLIER_VERSIONS[0]).into();
                result["serverInfo"] = own_name();
                Ok(result)
            }
            "server/discover" => {
                let mut result = capabilities(&settings);
                result["supportedVersions"] = json!([VERSION]);
                Ok(result)
            }
            "tools/list" => {
                // An agent that may not speak needs to know nothing about it.
                let tools = if settings.may_speak { vec![tool(&settings)] } else { Vec::new() };
                Ok(json!({"tools": tools}))
            }
            "tools/call" if parameters["name"] == TOOL => {
                let (text, is_error) = match self.pass_on(&settings, parameters) {
                    Ok(()) => ("Tom says it now, unless the user is in a call or dictating.".to_owned(), false),
                    Err(failure) => (failure.0, true),
                };
                Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
            }
            "tools/call" => Err(refusal(WRONG_PARAMETERS, "Unknown tool")),
            "ping" => Ok(json!({})),
            _ => Err(refusal(UNKNOWN_METHOD, "Method not found")),
        }
    }

    fn pass_on(&mut self, settings: &AgentSettings, parameters: &Value) -> Result<(), Failure> {
        if !settings.may_speak {
            return Err(Failure::new("The user has turned this off in Tom. Go on in writing, and don’t try it again."));
        }
        let given = &parameters["arguments"];
        let text = settings.speakable(given["text"].as_str().unwrap_or_default())?;
        let agent = name(introduction(parameters, "clientInfo")).or_else(|| self.agent.clone());
        let model = given["model"].as_str().map(short).filter(|model| !model.is_empty());
        (self.say)(AgentMessage::new(agent.unwrap_or_else(|| "Unknown agent".to_owned()), model, text))
    }
}

/// All that Tom can read of a damaged request.
#[derive(Deserialize)]
struct Identity {
    id: Value,
}

/// Earlier agents say their version only once, in the handshake.
fn check_version(parameters: &Value) -> Result<(), Value> {
    let Some(version) = introduction(parameters, "protocolVersion").as_str() else { return Ok(()) };
    if version != VERSION {
        let mut error = refusal(UNKNOWN_VERSION, "Unsupported protocol version");
        error["data"] = json!({"supported": [VERSION], "requested": version});
        return Err(error);
    }
    if !introduction(parameters, "clientCapabilities").is_object() {
        return Err(refusal(WRONG_PARAMETERS, "The capabilities of the client are missing"));
    }
    Ok(())
}

/// What newer agents say about themselves with every request.
fn introduction<'a>(parameters: &'a Value, what: &str) -> &'a Value {
    &parameters["_meta"][format!("io.modelcontextprotocol/{what}")]
}

fn refusal(code: i32, message: &str) -> Value {
    json!({"code": code, "message": message})
}

fn own_name() -> Value {
    json!({"name": "tom", "title": "Tom", "version": env!("CARGO_PKG_VERSION")})
}

fn capabilities(settings: &AgentSettings) -> Value {
    let mut result = json!({"capabilities": {"tools": {}}});
    if settings.may_speak {
        result["instructions"] = settings.introduction().into();
    }
    result
}

/// What the newest version wants in every answer.
fn add_what_is_new(result: &mut Value, method: &str) {
    result["resultType"] = "complete".into();
    result["_meta"] = json!({"io.modelcontextprotocol/serverInfo": own_name()});
    if method != "tools/call" {
        // Agents should ask again, because the user may change the settings.
        result["ttlMs"] = 0.into();
        result["cacheScope"] = "private".into();
    }
}

fn tool(settings: &AgentSettings) -> Value {
    json!({
        "name": TOOL,
        "title": "Speak to the user",
        "description": settings.rules(),
        "inputSchema": {
            "type": "object",
            "properties": {
                "text": {"type": "string", "description": "What to say"},
                "model": {"type": "string", "description": "The name of the model that you are. The user sees it beside the text."},
            },
            "required": ["text", "model"],
        },
        "annotations": {"destructiveHint": false, "openWorldHint": false},
    })
}

/// What the user knows an agent as: "Claude Code" for "claude-code", and "Codex" for "codex-mcp-client".
fn name(agent: &Value) -> Option<String> {
    let title = agent["title"].as_str().map(short).filter(|title| !title.is_empty());
    title.or_else(|| {
        let name = agent["name"].as_str()?;
        let name = name.trim_end_matches("-client").trim_end_matches("-mcp").replace(['-', '_'], " ");
        let words: Vec<String> = name.split_whitespace().map(with_capital).collect();
        Some(short(&words.join(" "))).filter(|name| !name.is_empty())
    })
}

fn short(name: &str) -> String {
    tidy(name).chars().take(LONGEST_NAME).collect()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::settings::Settings;
    use crate::testing::TemporaryFolder;

    /// Connects an agent, and returns its answers together with what Tom would say.
    fn talk(may_speak: bool, requests: &[Value]) -> (Vec<Value>, Vec<AgentMessage>) {
        let folder = TemporaryFolder::new();
        let store = SettingsStore::new(&*folder);
        store
            .save(&Settings { agents: AgentSettings { may_speak, ..Default::default() }, ..Default::default() })
            .unwrap();
        let said = RefCell::new(Vec::new());
        let mut server = AgentServer::new(store, |message| {
            said.borrow_mut().push(message);
            Ok(())
        });
        let answers = requests.iter().filter_map(|request| server.answer(&request.to_string()));
        let answers = answers.map(|answer| serde_json::from_str(&answer).unwrap()).collect();
        drop(server);
        (answers, said.into_inner())
    }

    fn call(text: &str) -> Value {
        let arguments = json!({"text": text, "model": "claude-opus-5-6"});
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "speak", "arguments": arguments}})
    }

    /// What Claude Code 2.1.358 sends.
    fn handshake(version: &str) -> Value {
        let agent = json!({"name": "claude-code", "title": "Claude Code", "version": "2.1.358"});
        let parameters = json!({"protocolVersion": version, "capabilities": {}, "clientInfo": agent});
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": parameters})
    }

    #[test]
    fn passes_on_what_an_agent_says_after_its_handshake() {
        let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        let (answers, said) = talk(true, &[handshake("2025-11-25"), initialized, call("The tests pass.")]);
        assert_eq!(answers.len(), 2, "a notification gets no answer");
        assert_eq!(answers[0]["result"]["protocolVersion"], "2025-11-25");
        assert!(answers[0]["result"]["instructions"].as_str().unwrap().contains("tool speak"));
        assert_eq!((&answers[1]["id"], &answers[1]["result"]["isError"]), (&json!(2), &json!(false)));
        let [message] = &said[..] else { panic!("{said:?}") };
        assert_eq!((message.agent.as_str(), message.model.as_deref()), ("Claude Code", Some("claude-opus-5-6")));
        assert_eq!(message.text, "The tests pass.");
        for version in EARLIER_VERSIONS {
            assert_eq!(talk(true, &[handshake(version)]).0[0]["result"]["protocolVersion"], version);
        }
        assert_eq!(talk(true, &[handshake("2031-01-01")]).0[0]["result"]["protocolVersion"], "2025-11-25");
    }

    /// The official library refused a ping that had more in it, until 2026.
    #[test]
    fn gives_earlier_agents_nothing_that_they_do_not_know() {
        let ping = json!({"jsonrpc": "2.0", "id": 3, "method": "ping"});
        let (answers, _) = talk(true, &[handshake("2025-06-18"), ping, call("Done.")]);
        assert_eq!(answers[1]["result"], json!({}));
        let parts: Vec<&String> = answers[2]["result"].as_object().unwrap().keys().collect();
        assert_eq!(parts, ["content", "isError"]);
    }

    #[test]
    fn knows_newer_agents_by_every_request() {
        let with_meta = |mut request: Value, version: &str| {
            request["params"]["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": version,
                "io.modelcontextprotocol/clientInfo": {"name": "codex-mcp-client", "version": "1"},
                "io.modelcontextprotocol/clientCapabilities": {},
            });
            request
        };
        let discover = json!({"jsonrpc": "2.0", "id": "a", "method": "server/discover"});
        let requests = [
            with_meta(discover.clone(), VERSION),
            with_meta(call("Done."), VERSION),
            with_meta(discover, "2031-01-01"),
            with_meta(call("Nobody hears this."), "2031-01-01"),
        ];
        let (answers, said) = talk(true, &requests);
        assert_eq!(answers[1]["result"]["resultType"], "complete");
        let found = &answers[0]["result"];
        assert_eq!((&found["supportedVersions"], &found["resultType"]), (&json!([VERSION]), &json!("complete")));
        assert_eq!((&found["ttlMs"], &found["cacheScope"]), (&json!(0), &json!("private")));
        assert_eq!((said.len(), said[0].agent.as_str()), (1, "Codex"));
        assert_eq!(
            (&answers[2]["error"]["code"], &answers[2]["error"]["data"]["supported"][0]),
            (&json!(-32022), &json!(VERSION))
        );
    }

    #[test]
    fn says_nothing_while_it_is_off() {
        let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
        let (answers, said) = talk(false, &[handshake("2025-06-18"), list.clone(), call("Hello.")]);
        assert!(answers[0]["result"]["instructions"].is_null());
        assert_eq!(answers[1]["result"]["tools"], json!([]));
        assert!(answers[2]["result"]["isError"] == true && said.is_empty());
        let tools = &talk(true, &[list]).0[0]["result"]["tools"];
        assert_eq!((&tools[0]["name"], tools.as_array().unwrap().len()), (&json!("speak"), 1));
    }

    #[test]
    fn tells_an_agent_what_to_do_better() {
        let (answers, said) = talk(true, &[call("I ran `cargo test`."), call("")]);
        assert!(said.is_empty() && answers.iter().all(|answer| answer["result"]["isError"] == true));
        assert!(answers[0]["result"]["content"][0]["text"].as_str().unwrap().contains("plain words"));
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        let request = |method: &str| json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {"name": "delete"}});
        let (answers, _) = talk(
            true,
            &[request("resources/list"), request("tools/call"), request("ping"), json!([]), json!({"id": 1})],
        );
        let codes: Vec<&Value> = answers.iter().map(|answer| &answer["error"]["code"]).collect();
        assert_eq!(codes, [&json!(-32601), &json!(-32602), &Value::Null, &json!(-32601)]);
        let parameters = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": VERSION}});
        let (answers, _) =
            talk(true, &[json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": parameters})]);
        assert_eq!(answers[0]["error"]["code"], -32602);
    }

    #[test]
    fn answers_what_it_cannot_read() {
        let mut server = AgentServer::new(SettingsStore::new("/nowhere"), |_| Ok(()));
        let half_an_emoji = r#"{"id":7,"method":"tools/call","params":{"text":"Done \ud83d"}}"#;
        for (line, id) in [("{", Value::Null), (half_an_emoji, json!(7))] {
            let answer: Value = serde_json::from_str(&server.answer(line).unwrap()).unwrap();
            assert_eq!((&answer["id"], &answer["error"]["code"]), (&id, &json!(-32700)));
        }
    }

    #[test]
    fn answers_several_requests_at_once() {
        let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        let several = json!([notification, call("First."), call("Second.")]);
        let (answers, said) = talk(true, &[several, json!([notification])]);
        assert_eq!((answers.len(), answers[0].as_array().unwrap().len(), said.len()), (1, 2, 2));
    }

    #[test]
    fn tells_an_agent_when_tom_cannot_say_it() {
        let folder = TemporaryFolder::new();
        let store = SettingsStore::new(&*folder);
        let agents = AgentSettings { may_speak: true, ..Default::default() };
        store.save(&Settings { agents, ..Default::default() }).unwrap();
        let mut server = AgentServer::new(store, |_| Err(Failure::new("The disk is full.")));
        let answer: Value = serde_json::from_str(&server.answer(&call("Done.").to_string()).unwrap()).unwrap();
        assert_eq!(answer["result"]["isError"], true);
        assert_eq!(answer["result"]["content"][0]["text"], "The disk is full.");
    }

    #[test]
    fn names_agents_as_people_know_them() {
        for (agent, expected) in [
            (json!({"name": "claude-code", "title": "Claude Code"}), Some("Claude Code")),
            (json!({"name": "claude-code"}), Some("Claude Code")),
            (json!({"name": "codex-mcp-client"}), Some("Codex")),
            (json!({"name": "Visual Studio Code"}), Some("Visual Studio Code")),
            (json!({"name": " ", "title": ""}), None),
            (Value::Null, None),
        ] {
            assert_eq!(name(&agent).as_deref(), expected);
        }
        assert_eq!(name(&json!({"title": "x".repeat(900)})).unwrap().len(), LONGEST_NAME);
    }
}
