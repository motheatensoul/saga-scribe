//! # File Operations Commands
//!
//! This module provides file I/O commands for project management and export.
//!
//! ## Project Archive Format (.teis)
//!
//! Saga-Scribe projects are stored as ZIP archives with the following structure:
//!
//! ```text
//! project.teis (ZIP)
//! ├── manifest.json        # Format version, template, dates
//! ├── source.dsl           # The shorthand
//! ├── output.xml           # A new document's compiled TEI-XML
//! ├── document.xml         # An imported document: the file as it now is
//! ├── profile.json         # …how it encodes its transcription
//! ├── records.json         # …replaced words still to be decided (by place and fingerprint)
//! ├── overrides.json       # A new document's words whose XML was set in the word panel
//! ├── annotations.json     # Annotations (lemmas, notes, …), by word number
//! ├── anchors.json         # The annotated words' fingerprints, by word number
//! ├── abbreviations.json   # The abbreviation store
//! └── metadata.json        # Manuscript metadata
//! ```
//!
//! The format is version 2.1 (Saga-Scribe 0.8.0). Projects in older formats
//! (saved by 0.7 and earlier, or by 0.8.0 development builds before 2.1) are
//! refused: their exported TEI-XML can be imported instead. When the format
//! changes, bump [`FORMAT_VERSION`] and keep the previous one loadable.
//!
//! All writes are atomic: data is written to a temporary file next to the target
//! and renamed over it, so a crash mid-save never leaves a truncated file.

use crate::annotations::AnnotationSet;
use crate::commands::parse::{ImportedSession, ImportedSource, NativeSession, SavedOverride, StagedDocument};
use crate::importer::tei::segments::Decision;
use crate::metadata::Metadata;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::State;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Result of opening a text file.
#[derive(Debug, Serialize, Deserialize)]
pub struct FileContent {
    /// The path that was opened
    pub path: String,
    /// The file's text content
    pub content: String,
}

#[tauri::command]
pub fn open_file(path: String) -> Result<FileContent, String> {
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    Ok(FileContent { path, content })
}

#[tauri::command]
pub fn load_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_file(path: String, content: String) -> Result<(), String> {
    write_file_atomic(Path::new(&path), content.as_bytes())
}

/// Writes the TEI-XML export, after libxml2 has read it: XML that isn't
/// well-formed is refused, not written.
#[tauri::command(async)]
pub async fn export_tei(path: String, tei_content: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        check_well_formed(&tei_content)?;
        write_file_atomic(Path::new(&path), tei_content.as_bytes())
    })
    .await
    .map_err(|e| format!("Export failed: {e}"))?
}

/// An error unless libxml2 reads `xml` as a well-formed document.
fn check_well_formed(xml: &str) -> Result<(), String> {
    let timer = crate::perf::timer();
    let result = crate::xml::check_well_formed(xml);
    timer.done("export.check", [("ok", result.is_ok().into())]);
    result.map_err(|e| format!("Not exported: the XML is not well-formed ({e}). Please report this as a bug."))
}

#[tauri::command]
pub fn export_html(path: String, html_content: String) -> Result<(), String> {
    write_file_atomic(Path::new(&path), html_content.as_bytes())
}

/// Writes `contents` to `path` without ever leaving a partially written file.
pub fn write_file_atomic(path: &Path, contents: &[u8]) -> Result<(), String> {
    write_atomic_with(path, |file| {
        file.write_all(contents)
            .map_err(|e| format!("Failed to write file: {}", e))
    })
}

/// Creates a temporary file beside `path`, lets `write` fill it, syncs it to disk
/// and renames it over `path`. On any failure the original file is untouched.
fn write_atomic_with(
    path: &Path,
    write: impl FnOnce(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("Invalid file path: {}", path.display()))?;
    let tmp_path = path.with_file_name(format!(".{}.tmp", file_name.to_string_lossy()));

    let result = File::create(&tmp_path)
        .map_err(|e| format!("Failed to create file: {}", e))
        .and_then(|mut file| {
            write(&mut file)?;
            file.sync_all()
                .map_err(|e| format!("Failed to flush file: {}", e))
        })
        .and_then(|_| {
            fs::rename(&tmp_path, path).map_err(|e| format!("Failed to replace file: {}", e))
        });

    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result
}

/// The project archive format written (see the module documentation).
const FORMAT_VERSION: &str = "2.1";

/// Project metadata stored in manifest.json within the archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectManifest {
    /// Archive format version ([`FORMAT_VERSION`])
    pub version: String,
    /// ID of the TEI template used
    pub template_id: String,
    /// ISO 8601 timestamp of creation
    pub created: String,
    /// ISO 8601 timestamp of last modification
    pub modified: String,
}

/// Complete project data loaded from a .teis archive.
///
/// This struct is returned by [`open_project`] and contains all data
/// needed to restore the editor state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectData {
    /// DSL source text from source.dsl
    pub source: String,
    /// A new document's compiled TEI-XML (`output.xml`), or an imported
    /// document's file (`document.xml`)
    pub output: String,
    /// Project metadata from manifest.json
    pub manifest: ProjectManifest,
    /// Manuscript metadata
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Metadata>,
    /// Full annotation set including lemmas, semantics, paleography
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotations: Option<AnnotationSet>,
    /// An imported document as it was saved (`document.xml`): the file the
    /// session works on, kept in the backend
    #[serde(skip)]
    pub document_xml: Option<String>,
    /// Its profile (`profile.json`)
    #[serde(skip)]
    pub profile: Option<crate::document::profile::Profile>,
    /// Its records still open when saved (`records.json`)
    #[serde(skip)]
    pub saved_records: Vec<crate::importer::tei::patching::SavedRecord>,
    /// A new document's words whose XML was set in the word panel
    /// (`overrides.json`)
    #[serde(skip)]
    pub overrides: Vec<SavedOverride>,
    /// The abbreviation store (`abbreviations.json`)
    #[serde(default)]
    pub abbreviations: crate::importer::tei::abbreviations::Store,
    /// Annotations dropped because their words couldn't be found again in
    /// the saved file (`anchors.json`)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unplaced_annotations: usize,
}

/// Saves a project to a .teis archive file.
///
/// Creates a ZIP archive containing all project data, in format
/// [`FORMAT_VERSION`].
///
/// With `decisions_json` (the answers for replaced words), the project is an
/// imported document: its manifest and original file come from the
/// document the backend holds ([`ImportedSession`]).
///
/// Replies with why the compiled TEI-XML (`output.xml`) isn't well-formed,
/// if it isn't: the project is saved all the same, as its shorthand is what
/// it is made from, but the editor warns about it.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn save_project(
    session: State<'_, ImportedSession>,
    native: State<'_, NativeSession>,
    path: String,
    source: String,
    output: String,
    template_id: String,
    metadata_json: Option<String>,
    annotations_json: Option<String>,
    decisions_json: Option<String>,
    abbreviations_json: Option<String>,
) -> Result<Option<String>, String> {
    let session = session.inner().clone();
    let fields = ProjectFields { source, output, template_id, metadata_json, annotations_json, abbreviations_json };
    // A new document's words whose XML was set in the word panel
    let overrides = if decisions_json.is_none() { native.saved_overrides() } else { Vec::new() };
    tauri::async_runtime::spawn_blocking(move || {
        let timer = crate::perf::timer();
        let not_well_formed = crate::xml::check_well_formed(&fields.output).err();
        let result = save_project_with(&session, Path::new(&path), fields, decisions_json, overrides);
        timer.done("save_project", [("ok", result.is_ok().into()), ("well_formed", not_well_formed.is_none().into())]);
        result.map(|()| not_well_formed)
    })
    .await
    .map_err(|e| format!("Saving failed: {e}"))?
}

/// What the editor sends to save a project, besides an imported document's
/// answers for replaced words.
pub(crate) struct ProjectFields {
    pub source: String,
    pub output: String,
    pub template_id: String,
    pub metadata_json: Option<String>,
    pub annotations_json: Option<String>,
    /// The abbreviation store (`abbreviations.json`)
    pub abbreviations_json: Option<String>,
}

/// Saves a project at `path` (see [`save_project`]).
#[cfg(test)]
pub(crate) fn save_project_at(
    session: &ImportedSession,
    path: &Path,
    fields: ProjectFields,
    decisions_json: Option<String>,
) -> Result<(), String> {
    save_project_with(session, path, fields, decisions_json, Vec::new())
}

/// [`save_project_at`], with a new document's words whose XML was set in
/// the word panel (`overrides.json`).
pub(crate) fn save_project_with(
    session: &ImportedSession,
    path: &Path,
    fields: ProjectFields,
    decisions_json: Option<String>,
    overrides: Vec<SavedOverride>,
) -> Result<(), String> {
    let ProjectFields { source, output, template_id, metadata_json, annotations_json, abbreviations_json } = fields;
    // An imported document is saved as the file now is (`document.xml`),
    // with its profile and the records still open
    let imported = match decisions_json {
        Some(json) => {
            let decisions: HashMap<usize, Decision> =
                serde_json::from_str(&json).map_err(|e| format!("Failed to read the answers for replaced words: {e}"))?;
            let parts = session.with_current(|document| -> Result<(String, String), String> {
                let profile = serde_json::to_string_pretty(&document.profile()).map_err(|e| e.to_string())?;
                let records = serde_json::to_string(&document.open_records(&output, &decisions)?).map_err(|e| e.to_string())?;
                Ok((profile, records))
            })?;
            Some(parts.ok_or("No imported document is loaded")??)
        }
        None => None,
    };
    // The annotated words' fingerprints, to find them again if the file
    // changes outside the app (`anchors.json`)
    let anchors_json = match annotations_json.as_deref().map(serde_json::from_str::<AnnotationSet>) {
        Some(Ok(set)) if !set.annotations.is_empty() => {
            let anchors = word_anchors(&output, &annotated_words(&set))?;
            Some(serde_json::to_string(&anchors).map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    let overrides_json = match overrides.is_empty() {
        true => None,
        false => Some(serde_json::to_string(&overrides).map_err(|e| e.to_string())?),
    };
    let (document_xml, profile_json, records_json, output) = match imported {
        Some((profile, records)) => (Some(output), Some(profile), Some(records), None),
        None => (None, None, None, Some(output)),
    };
    write_atomic_with(path, |file| {
        write_project_archive(
            file,
            ProjectContents {
                source,
                output,
                template_id,
                metadata_json,
                annotations_json,
                document_xml,
                profile_json,
                records_json,
                anchors_json,
                overrides_json,
                abbreviations_json,
            },
        )
    })
}

/// Everything written into a project archive.
#[derive(Default)]
struct ProjectContents {
    source: String,
    /// The compiled TEI-XML of a new document (`output.xml`)
    output: Option<String>,
    template_id: String,
    metadata_json: Option<String>,
    annotations_json: Option<String>,
    /// An imported document: the file as it now is, its profile and the
    /// records still open
    document_xml: Option<String>,
    profile_json: Option<String>,
    records_json: Option<String>,
    /// The fingerprints of the annotated words, by word number
    anchors_json: Option<String>,
    /// A new document's words whose XML was set in the word panel
    overrides_json: Option<String>,
    /// The abbreviation store
    abbreviations_json: Option<String>,
}

fn write_project_archive(file: &mut File, contents: ProjectContents) -> Result<(), String> {
    let ProjectContents {
        source,
        output,
        template_id,
        metadata_json,
        annotations_json,
        document_xml,
        profile_json,
        records_json,
        anchors_json,
        overrides_json,
        abbreviations_json,
    } = contents;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    // Write source.dsl
    zip.start_file("source.dsl", options)
        .map_err(|e| format!("Failed to start source.dsl: {}", e))?;
    zip.write_all(source.as_bytes())
        .map_err(|e| format!("Failed to write source.dsl: {}", e))?;

    let mut put = |name: &str, content: &str| -> Result<(), String> {
        zip.start_file(name, options).map_err(|e| format!("Failed to start {name}: {e}"))?;
        zip.write_all(content.as_bytes()).map_err(|e| format!("Failed to write {name}: {e}"))
    };
    if let Some(output) = &output {
        put("output.xml", output)?;
    }
    if let Some(document) = &document_xml {
        put("document.xml", document)?;
    }
    if let Some(profile) = &profile_json {
        put("profile.json", profile)?;
    }
    if let Some(records) = &records_json {
        put("records.json", records)?;
    }
    if let Some(anchors) = &anchors_json {
        put("anchors.json", anchors)?;
    }
    if let Some(overrides) = &overrides_json {
        put("overrides.json", overrides)?;
    }
    if let Some(abbreviations) = abbreviations_json.as_deref().filter(|json| *json != "{}") {
        put("abbreviations.json", abbreviations)?;
    }

    if let Some(annotations) = &annotations_json {
        put("annotations.json", annotations)?;
    }
    if let Some(metadata) = &metadata_json {
        put("metadata.json", metadata)?;
    }

    // Create and write manifest.json
    let now = chrono_lite_now();
    let manifest = ProjectManifest {
        version: FORMAT_VERSION.to_string(),
        template_id,
        created: now.clone(),
        modified: now,
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed to serialize manifest: {}", e))?;
    zip.start_file("manifest.json", options)
        .map_err(|e| format!("Failed to start manifest.json: {}", e))?;
    zip.write_all(manifest_json.as_bytes())
        .map_err(|e| format!("Failed to write manifest.json: {}", e))?;

    zip.finish()
        .map_err(|e| format!("Failed to finalize archive: {}", e))?;

    Ok(())
}

/// A project as the editor gets it: an imported document stays in the
/// backend, staged ([`ImportedSession::stage`]), instead of its manifest and
/// original file.
#[derive(Debug, Serialize)]
pub struct OpenedProject {
    #[serde(flatten)]
    pub project: ProjectData,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported: Option<StagedDocument>,
    /// How many places of the shorthand were rewritten to read as the file
    /// is projected now (a project saved with older import rules)
    #[serde(skip_serializing_if = "is_zero")]
    pub rewritten: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Opens a .teis project archive and loads all contained data; an imported
/// document is read into its tree and staged.
#[tauri::command(async)]
pub async fn open_project(
    path: String,
    session: State<'_, ImportedSession>,
    native: State<'_, NativeSession>,
) -> Result<OpenedProject, String> {
    let session = session.inner().clone();
    let native = native.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let timer = crate::perf::timer();
        let mut project = read_project(&path)?;
        // A new document's words set in the word panel: its first compile takes them
        native.restore(std::mem::take(&mut project.overrides));
        let (imported, rewritten) = stage_project(&mut project, &session)?;
        timer.done("open_project", [("imported", imported.is_some().into()), ("rewritten", rewritten.into())]);
        Ok(OpenedProject { project, imported, rewritten })
    })
    .await
    .map_err(|e| format!("Opening failed: {e}"))?
}

/// Stages the imported document of `project`, if it has one: the file is
/// read as when it was imported, with its saved profile; the stored shorthand
/// is kept where it reads as the file ([`keep_as_written`]), and the open
/// records find their words again. Returns the staged document and how many
/// places of the shorthand were rewritten (where the file was changed outside
/// the app, or this version writes its shorthand differently).
///
/// [`keep_as_written`]: crate::importer::tei::patching::keep_as_written
pub(crate) fn stage_project(project: &mut ProjectData, session: &ImportedSession) -> Result<(Option<StagedDocument>, usize), String> {
    let Some(xml) = project.document_xml.take() else {
        return Ok((None, 0));
    };
    let profile = project.profile.take();
    let line_edition = profile.as_ref().map(|p| p.line_edition.clone());
    // The shorthand was written with the project's store
    let store = (!project.abbreviations.is_empty()).then_some(&project.abbreviations);
    let import = crate::importer::tei::parse_with_store(&xml, line_edition, store)?;
    let mut document = import.imported_document.ok_or("The saved document has no body")?;
    if let Some(mut profile) = profile {
        // Inferred from the file, not saved
        profile.inline_levels = document.profile.take().map(|p| p.inline_levels).unwrap_or_default();
        document.profile = Some(profile);
    }
    let (dsl, rewritten) = crate::importer::tei::patching::keep_as_written(&project.source, &import.dsl);
    project.source = dsl;
    let mut source = ImportedSource::new(
        document,
        import.original_body_xml.unwrap_or_default(),
        import.original_preamble.unwrap_or_default(),
        import.original_postamble.unwrap_or_default(),
    );
    let lost = source.restore_records(std::mem::take(&mut project.saved_records));
    if lost > 0 {
        log::warn!("{lost} replaced word(s) still to be decided couldn't be found in the saved file");
    }
    Ok((Some(session.stage(source)?), rewritten))
}

/// Reads a .teis project archive. Archives in a format older than
/// [`FORMAT_VERSION`] are refused.
pub fn read_project(path: &str) -> Result<ProjectData, String> {
    let path = PathBuf::from(path);
    let file = File::open(&path).map_err(|e| format!("Failed to open file: {}", e))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Failed to read archive: {}", e))?;

    let manifest_str = read_zip_file(&mut archive, "manifest.json")?;
    let manifest: ProjectManifest = serde_json::from_str(&manifest_str)
        .map_err(|e| format!("Failed to parse manifest.json: {}", e))?;
    check_format(&manifest.version)?;

    let source = read_zip_file(&mut archive, "source.dsl")?;

    // An imported document, saved as the file was
    // An imported document, saved as the file was (2.0)
    let document_xml = read_zip_file(&mut archive, "document.xml").ok();
    let profile = read_zip_file(&mut archive, "profile.json").ok().and_then(|json| serde_json::from_str(&json).ok());
    let abbreviations = match read_zip_file(&mut archive, "abbreviations.json") {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("Failed to parse abbreviations.json: {e}"))?,
        Err(_) => Default::default(),
    };
    let overrides = match read_zip_file(&mut archive, "overrides.json") {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("Failed to parse overrides.json: {e}"))?,
        Err(_) => Vec::new(),
    };
    let saved_records = match read_zip_file(&mut archive, "records.json") {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("Failed to parse records.json: {e}"))?,
        Err(_) => Vec::new(),
    };

    // A new document's compiled XML (an imported document's is the saved file)
    let output = match read_zip_file(&mut archive, "output.xml") {
        Ok(output) => output,
        Err(e) => document_xml.clone().ok_or(e)?,
    };
    let metadata: Option<Metadata> = read_zip_file(&mut archive, "metadata.json")
        .ok()
        .and_then(|meta_str| serde_json::from_str(&meta_str).ok());
    let mut annotations: Option<AnnotationSet> = read_zip_file(&mut archive, "annotations.json")
        .ok()
        .and_then(|ann_str| serde_json::from_str(&ann_str).ok());

    // Annotated words found again by their fingerprints, in the file
    // as saved: if it was changed outside the app, they follow their words
    let mut unplaced_annotations = 0;
    if let (Some(set), Ok(json)) = (annotations.as_mut(), read_zip_file(&mut archive, "anchors.json")) {
        let anchors: std::collections::BTreeMap<usize, String> =
            serde_json::from_str(&json).map_err(|e| format!("Failed to parse anchors.json: {e}"))?;
        let xml = document_xml.as_deref().unwrap_or(&output);
        unplaced_annotations = reanchor(set, xml, &anchors)?;
        if unplaced_annotations > 0 {
            log::warn!("{unplaced_annotations} annotation(s) couldn't be placed: their words aren't in the file any more");
        }
    }

    Ok(ProjectData {
        source,
        output,
        manifest,
        metadata,
        annotations,
        document_xml,
        profile,
        saved_records,
        overrides,
        abbreviations,
        unplaced_annotations,
    })
}

/// The word numbers `set`'s annotations refer to.
fn annotated_words(set: &AnnotationSet) -> std::collections::BTreeSet<usize> {
    use crate::annotations::AnnotationTarget;
    set.annotations
        .iter()
        .flat_map(|a| match &a.target {
            AnnotationTarget::Word { word_index } | AnnotationTarget::Character { word_index, .. } => vec![*word_index],
            AnnotationTarget::Span { start_word, end_word } => vec![*start_word, *end_word],
        })
        .map(|n| n as usize)
        .collect()
}

/// The fingerprints of `words` (word numbers) in the document `xml`.
fn word_anchors(xml: &str, words: &std::collections::BTreeSet<usize>) -> Result<std::collections::BTreeMap<usize, String>, String> {
    use crate::document::anchor::{body_words, fingerprint};
    let tree = crate::document::Tree::parse(xml)?;
    let nodes = body_words(&tree);
    Ok(words.iter().filter_map(|&n| Some((n, fingerprint(&tree, *nodes.get(n)?)))).collect())
}

/// Moves `set`'s annotations to their words as found by `anchors` in the
/// document `xml` (a word changed outside the app is looked for nearby);
/// those whose word can't be found are dropped. Returns how many.
fn reanchor(set: &mut AnnotationSet, xml: &str, anchors: &std::collections::BTreeMap<usize, String>) -> Result<usize, String> {
    use crate::annotations::AnnotationTarget;
    use crate::document::anchor::{body_words, find_word};
    let tree = crate::document::Tree::parse(xml)?;
    let nodes = body_words(&tree);
    let moved: HashMap<u32, Option<u32>> = anchors
        .iter()
        .map(|(&n, print)| (n as u32, find_word(&tree, &nodes, n, print).map(|m| m as u32)))
        .collect();
    let place = |n: u32| moved.get(&n).copied().unwrap_or(Some(n));
    let before = set.annotations.len();
    set.annotations.retain_mut(|a| {
        let placed = match &mut a.target {
            AnnotationTarget::Word { word_index } | AnnotationTarget::Character { word_index, .. } => {
                place(*word_index).map(|m| *word_index = m).is_some()
            }
            AnnotationTarget::Span { start_word, end_word } => match (place(*start_word), place(*end_word)) {
                (Some(s), Some(e)) if s <= e => {
                    (*start_word, *end_word) = (s, e);
                    true
                }
                _ => false,
            },
        };
        // Lemma IDs are made from the word number (`lemma-<n>`)
        if let AnnotationTarget::Word { word_index } = &a.target {
            if a.id.starts_with("lemma-") {
                a.id = format!("lemma-{word_index}");
            }
        }
        placed
    });
    Ok(before - set.annotations.len())
}

/// An error unless `version` is a project format this version reads
/// ([`FORMAT_VERSION`]).
fn check_format(version: &str) -> Result<(), String> {
    match version {
        FORMAT_VERSION => Ok(()),
        _ if version_number(version) > version_number(FORMAT_VERSION) => Err(format!(
            "This project was saved by a newer version of Saga-Scribe (project format {version}). Update Saga-Scribe to open it."
        )),
        _ => Err(format!(
            "This project was saved by an older version of Saga-Scribe (project format {version}), which this version can't open. Open it in the version that saved it, export its TEI-XML and import that here."
        )),
    }
}

/// A format version (`"2.1"`) as numbers, to compare.
fn version_number(version: &str) -> (u32, u32) {
    let mut parts = version.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

fn read_zip_file<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<String, String> {
    let mut file = archive
        .by_name(name)
        .map_err(|e| format!("Failed to find {} in archive: {}", name, e))?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .map_err(|e| format!("Failed to read {}: {}", name, e))?;
    Ok(contents)
}

// Simple ISO 8601 timestamp without external crate
fn chrono_lite_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    // Convert to rough ISO format (not perfect but good enough)
    let days_since_epoch = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    // Approximate year/month/day calculation
    let mut year = 1970;
    let mut remaining_days = days_since_epoch as i64;

    loop {
        let days_in_year = if is_leap_year(year) { 366 } else { 365 };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        year += 1;
    }

    let days_in_months: [i64; 12] = if is_leap_year(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut month = 1;
    for days in days_in_months.iter() {
        if remaining_days < *days {
            break;
        }
        remaining_days -= days;
        month += 1;
    }
    let day = remaining_days + 1;

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hours, minutes, seconds
    )
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_older_and_newer_formats_are_refused() {
        assert!(check_format(FORMAT_VERSION).is_ok());
        for old in ["1.8", "2.0"] {
            assert!(check_format(old).unwrap_err().contains("older version"), "{old}");
        }
        assert!(check_format("2.2").unwrap_err().contains("newer version"));
        assert!(check_format("10.0").unwrap_err().contains("newer version"));
    }

    #[test]
    fn test_project_archive_roundtrip() {
        let dir = std::env::temp_dir().join(format!("saga-scribe-project-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.teis");

        write_atomic_with(&path, |file| {
            write_project_archive(
                file,
                ProjectContents {
                    source: "//1 maþr".into(),
                    output: Some("<TEI/>".into()),
                    template_id: "menota".into(),
                    abbreviations_json: Some(r#"{":bar:":["onun"]}"#.into()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
        let project = read_project(&path.to_string_lossy()).unwrap();

        assert_eq!(project.source, "//1 maþr");
        assert_eq!(project.output, "<TEI/>");
        assert_eq!(project.manifest.version, FORMAT_VERSION);
        assert_eq!(project.manifest.template_id, "menota");
        assert_eq!(project.abbreviations.get(":bar:").map(Vec::as_slice), Some(["onun".to_string()].as_slice()));
        assert!(project.document_xml.is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_write_file_atomic_replaces_and_cleans_up() {
        let dir = std::env::temp_dir().join(format!("saga-scribe-atomic-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.xml");
        fs::write(&path, "old").unwrap();

        write_file_atomic(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert!(!dir.join(".out.xml.tmp").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_export_refuses_xml_that_is_not_well_formed() {
        assert!(check_well_formed("<TEI><text>a &thorn; b</text></TEI>").is_ok());
        let error = check_well_formed("<TEI><text><w>a</text></TEI>").unwrap_err();
        assert!(error.starts_with("Not exported"), "{error}");
    }
    #[test]
    fn annotations_follow_their_words_by_fingerprint() {
        use crate::annotations::{Annotation, AnnotationSet, AnnotationTarget};
        let saved = r#"<TEI><text><body><p><w lemma="a">a</w> <w lemma="b">b</w> <w>c</w></p></body></text></TEI>"#;
        let note = |id: &str, target: AnnotationTarget| -> Annotation {
            serde_json::from_value(serde_json::json!({
                "id": id, "type": "note", "target": target, "value": {"kind": "note", "text": "x"}
            }))
            .unwrap()
        };
        let mut set = AnnotationSet::new();
        set.annotations = vec![
            note("lemma-1", AnnotationTarget::Word { word_index: 1 }),
            note("n2", AnnotationTarget::Span { start_word: 1, end_word: 2 }),
            note("n3", AnnotationTarget::Word { word_index: 2 }),
        ];
        let anchors = word_anchors(saved, &annotated_words(&set)).unwrap();
        assert_eq!(anchors.get(&1).map(String::as_str), Some("b|b"));
        // A word added before them outside the app; "c" deleted
        let changed = r#"<TEI><text><body><p><w>z</w> <w lemma="a">a</w> <w lemma="b">b</w></p></body></text></TEI>"#;
        let lost = reanchor(&mut set, changed, &anchors).unwrap();
        assert_eq!(lost, 2);
        let [kept] = set.annotations.as_slice() else { panic!("{:?}", set.annotations) };
        assert_eq!((kept.id.as_str(), &kept.target), ("lemma-2", &AnnotationTarget::Word { word_index: 2 }));
    }

}
