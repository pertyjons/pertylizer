//! Read a single immutable V2 project without mounting a Studio window.
use crate::{document::Error, song::Song};
use std::{ffi::OsString, path::Path};
use synth_project_v2::{
    authoring::{
        revision::{ProjectRevision, ProjectSnapshot},
        symbolic::{AuthoredNoteCount, PatternSymbolicAnalysis, SymbolicLimits, analyze_pattern},
    },
    identity::PatternId,
};

use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use synth_project_v2::authoring::symbolic::ChordQuality;

mod pipes;

pub(crate) fn run(args: &[OsString]) -> Result<(), Error> {
    let [project, path, options @ ..] = args else {
        return Err(USAGE.into());
    };
    if project != "--project" || path.is_empty() {
        return Err(USAGE.into());
    }
    let grants = match options {
        [] => Grants::None,
        [overview] if overview == "--allow-project" => Grants::Overview,
        [overview, analysis] if overview == "--allow-project" && analysis == "--allow-analysis" => {
            Grants::Analysis
        }
        _ => return Err(USAGE.into()),
    };
    let pipes = pipes::Connection::claim()?;
    let reader = Reader::new(Library::open(Path::new(path))?, grants);
    pipes.serve(reader)
}

const USAGE: &str =
    "Usage: pertylizer-studio --mcp-v2 --project FILE.ptz.zip [--allow-project [--allow-analysis]]";

struct Library {
    snapshot: ProjectSnapshot,
}

impl Library {
    fn open(path: &Path) -> Result<Self, Error> {
        let song = Song::open_native(path)?;
        Ok(Self {
            snapshot: song.core.snapshot(),
        })
    }

    fn revision(&self) -> ProjectRevision {
        self.snapshot.revision()
    }

    fn overview(&self, args: Overview) -> CallToolResult {
        let doc = self.snapshot.document().data();
        let revision = self.revision().to_string();
        let mut patterns = doc.patterns.iter();
        if let Some(after) = args.after {
            let Some(id) = after.resolve(self) else {
                return rejected("invalid_cursor");
            };
            if !patterns.any(|p| p.id == id) {
                return rejected("invalid_cursor");
            }
        }
        let ids: Vec<_> = patterns
            .by_ref()
            .take(32)
            .map(|p| p.id.to_string())
            .collect();
        let next = patterns
            .next()
            .map(|_| json!({"revision":revision,"pattern":ids.last()}));
        CallToolResult::structured(json!({
            "revision":revision, "tracks":doc.tracks.len(), "instruments":doc.instruments.len(),
            "pattern_count":doc.patterns.len(),"patterns":ids,"next":next
        }))
    }

    fn analyze(&self, pattern: PatternId) -> Result<PatternSymbolicAnalysis, Error> {
        Ok(analyze_pattern(
            &self.snapshot,
            pattern,
            SymbolicLimits {
                notes: AuthoredNoteCount::new(4096),
            },
        )?)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grants {
    None,
    Overview,
    Analysis,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Selection {
    /// Exact instance-qualified revision returned by v2_project.
    revision: String,
    /// Pattern ID as a canonical unsigned decimal string.
    pattern: String,
}

impl Selection {
    fn resolve(&self, library: &Library) -> Option<PatternId> {
        if self.revision != library.revision().to_string() {
            return None;
        }
        self.pattern.parse().ok()
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Overview {
    /// Omit for the first page. Otherwise pass the preceding next object unchanged.
    #[serde(default, deserialize_with = "cursor")]
    #[schemars(with = "Selection")]
    after: Option<Selection>,
}

fn cursor<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<Selection>, D::Error> {
    Selection::deserialize(input).map(Some)
}

struct Reader {
    project: Library,
    grants: Grants,
    tools: ToolRouter<Self>,
}

impl Reader {
    fn new(project: Library, grants: Grants) -> Self {
        let mut tools = Self::tool_router();
        if grants == Grants::None {
            tools.remove_route("v2_project");
        }
        if grants != Grants::Analysis {
            tools.remove_route("v2_analyze_pattern");
        }
        Self {
            project,
            grants,
            tools,
        }
    }
}

fn rejected(code: &str) -> CallToolResult {
    CallToolResult::structured_error(json!({"code":code}))
}

fn quality(chord: ChordQuality) -> &'static str {
    match chord {
        ChordQuality::Major => "major",
        ChordQuality::Minor => "minor",
        ChordQuality::Diminished => "diminished",
        ChordQuality::Augmented => "augmented",
        ChordQuality::SuspendedSecond => "sus2",
        ChordQuality::SuspendedFourth => "sus4",
        ChordQuality::MajorSeventh => "major7",
        ChordQuality::MinorSeventh => "minor7",
        ChordQuality::DominantSeventh => "dominant7",
        ChordQuality::HalfDiminishedSeventh => "half_diminished7",
        ChordQuality::DiminishedSeventh => "diminished7",
        ChordQuality::MajorSixth => "major6",
        ChordQuality::MinorSixth => "minor6",
    }
}

#[tool_router]
impl Reader {
    #[tool(
        description = "Read the open V2 project counts and up to 32 pattern IDs in document order. Pass next as after until next is null.",
        annotations(read_only_hint = true)
    )]
    fn v2_project(&self, Parameters(args): Parameters<Overview>) -> CallToolResult {
        if self.grants == Grants::None || !pipes::peer_present() {
            return rejected("unavailable");
        }
        self.project.overview(args)
    }

    #[tool(
        description = "Analyze authored MIDI notes of one V2 pattern (up to 4096 notes). Pitch classes use C=0. Chords are exact pitch-class candidates, not an audio measurement.",
        annotations(read_only_hint = true)
    )]
    fn v2_analyze_pattern(&self, Parameters(args): Parameters<Selection>) -> CallToolResult {
        if self.grants != Grants::Analysis || !pipes::peer_present() {
            return rejected("unavailable");
        }
        let Some(id) = args.resolve(&self.project) else {
            return rejected("invalid_selection");
        };
        let Ok(report) = self.project.analyze(id) else {
            return rejected("analysis_unavailable");
        };
        let classes: Vec<_> = report
            .pitch_classes()
            .iter()
            .map(|&class| json!({"class":class.get(),"notes":report.class_count(class).get()}))
            .collect();
        let chords: Vec<_> = report
            .chord_candidates()
            .iter()
            .map(|c| json!({"root":c.root.get(),"quality":quality(c.quality)}))
            .collect();
        CallToolResult::structured(
            json!({"revision":report.revision().to_string(),"pattern":report.pattern().to_string(),
            "note_count":report.note_count().get(),"midi_range":report.pitch_range().map(|range|[range.low().as_u8(),range.high().as_u8()]),
            "pitch_classes":classes,"chords":chords}),
        )
    }
}

#[tool_handler(router = self.tools)]
impl ServerHandler for Reader {
    async fn list_tools(
        &self,
        request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        use rmcp::model::{CacheScope, ListToolsResult, ProtocolVersion};
        if request.is_some_and(|page| page.cursor.is_some()) {
            return Err(rmcp::ErrorData::invalid_params("No further tools", None));
        }
        let list = ListToolsResult::with_all_items(self.tools.list_all());
        Ok(
            if context
                .protocol_version()
                .is_some_and(|v| v >= ProtocolVersion::V_2026_07_28)
            {
                list.with_ttl_ms(0).with_cache_scope(CacheScope::Private)
            } else {
                list
            },
        )
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("pertylizer-v2-read", env!("CARGO_PKG_VERSION")),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth_project_v2::{authoring::symbolic::ChordQuality, note_grid::PitchClass};

    #[test]
    fn native_analysis_is_read_only_and_bound_to_one_open_lifetime() -> Result<(), Error> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("source.ptz.zip");
        let bytes = include_bytes!(
            "../../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip"
        );
        std::fs::write(&path, bytes)?;
        let first = Library::open(&path)?;
        let revision = first.revision();
        let pattern = PatternId::try_from(11)?;
        let analysis = first.analyze(pattern)?;
        assert_eq!(analysis.pattern(), pattern);
        assert_eq!(analysis.revision(), revision);
        assert_eq!(analysis.note_count().get(), 4);
        let a = PitchClass::try_from(9)?;
        assert_eq!(analysis.class_count(a).get(), 2);
        assert!(
            analysis
                .chord_candidates()
                .iter()
                .any(|chord| chord.root == a && chord.quality == ChordQuality::Minor)
        );
        assert!(first.analyze(PatternId::try_from(12)?).is_err());
        let next = Library::open(&path)?;
        assert!(
            Selection {
                revision: revision.to_string(),
                pattern: pattern.to_string()
            }
            .resolve(&next)
            .is_none()
        );
        assert_eq!(std::fs::read(path)?, bytes);
        let reader = Reader::new(first, Grants::Analysis);
        assert_eq!(reader.tools.list_all().len(), 2);
        let restricted = Reader::new(next, Grants::Overview);
        assert_eq!(restricted.tools.list_all().len(), 1);
        assert!(restricted.tools.get("v2_analyze_pattern").is_none());
        Ok(())
    }

    #[test]
    fn cursor_is_scoped_to_the_originating_snapshot() -> Result<(), Error> {
        use synth_project_v2::{
            authoring::operations::{PatternDraft, ProjectOperation},
            patterns::ClipLength,
        };
        let mut song = Song::connection_lab()?;
        for _ in 0..32 {
            song.apply(ProjectOperation::CreatePattern(PatternDraft {
                name: "Test".into(),
                description: String::new(),
                length: ClipLength::try_from(960)?,
                note_graph: None,
                notes: Vec::new(),
            }))?;
        }
        let library = Library {
            snapshot: song.core.snapshot(),
        };
        let first = library
            .overview(Overview { after: None })
            .structured_content
            .ok_or("Missing page")?;
        assert_eq!(first["patterns"].as_array().ok_or("Patterns")?.len(), 32);
        let cursor = first["next"].clone();
        assert_eq!(cursor["pattern"], first["patterns"][31]);
        let more = || -> Result<Overview, Error> {
            Ok(Overview {
                after: Some(serde_json::from_value(cursor.clone())?),
            })
        };
        let last = library
            .overview(more()?)
            .structured_content
            .ok_or("Missing page")?;
        assert_eq!(last["patterns"].as_array().ok_or("Patterns")?.len(), 1);
        assert!(last["next"].is_null());
        song.core.change_history(
            library.revision().expected(),
            synth_project_v2::authoring::operations::HistoryDirection::Undo,
        )?;
        let changed = Library {
            snapshot: song.core.snapshot(),
        };
        assert_eq!(changed.overview(more()?).is_error, Some(true));
        Ok(())
    }
}
