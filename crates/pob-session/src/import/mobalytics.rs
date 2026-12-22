//! The build of a Mobalytics page: the build code of its author, or the `PoE` 2 build planner file
//! of each variant. The API of the site gives both without a login.

use std::time::{Duration, Instant};

use pob_build::{
    BuildInputKind, BuildLink, BuildLinkSource, MobalyticsPage, check_build_input, find_build_link,
};
use pob_core::Game;
use serde_json::{Value, json};

use super::TransferError;
use super::transport::{Answer, Request, TIME_LIMIT, read_text};

/// The most characters of an error message of the site that the user sees.
const MESSAGE_LENGTH: usize = 200;

/// What a page has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PageBuild {
    /// A build code.
    Code(String),
    /// The address of a raw build code on the build site `site`.
    CodeAt { site: &'static str, url: String },
    /// A JSON array of build planner files.
    PlannerFiles(String),
}

/// The names of a game in the API.
struct Api {
    url: &'static str,
    root: &'static str,
}

const fn api(game: Game) -> Api {
    match game {
        Game::Poe1 => Api {
            url: "https://mobalytics.gg/api/poe/v1/graphql/query",
            root: "poe",
        },
        Game::Poe2 => Api {
            url: "https://mobalytics.gg/api/poe-2/v1/graphql/query",
            root: "poe2",
        },
    }
}

/// Gets the build of `page` with `send`. It sends one request, and one more for planner files.
/// `link` is the address of the page, which the planner files get.
pub(super) fn download_page(
    page: &MobalyticsPage,
    link: &str,
    mut send: impl FnMut(Request<'_>, Duration) -> Result<Answer, TransferError>,
) -> Result<PageBuild, TransferError> {
    let start = Instant::now();
    let api = api(page.game);
    let mut ask = |fields: &str| {
        let time_left = TIME_LIMIT.saturating_sub(start.elapsed());
        if time_left.is_zero() {
            return Err(TransferError::Timeout);
        }
        let query = format!("{{ {} {{ documents {{ {fields} }} }} }}", api.root);
        let body = json!({ "query": query }).to_string();
        let request = Request::PostJson {
            url: api.url,
            body: &body,
        };
        documents(send(request, time_left)?, api.root)
    };

    let found = ask(&page_fields(page))?;
    let document = document(&found["page"])?;
    let code = document["data"]["pobCode"].as_str().unwrap_or("").trim();
    if let Some(build) = author_code(code, page.game) {
        return Ok(build);
    }
    let variants: Vec<&str> = document["data"]["buildVariants"]["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|variant| variant["id"].as_str())
        .collect();
    let id = document["id"].as_str().unwrap_or("");
    if variants.is_empty() || id.is_empty() {
        return Err(TransferError::NoBuildData);
    }
    let found = ask(&file_fields(id, &variants))?;
    let files = (0..variants.len())
        .map(|index| planner_file(&found[file_name(index)], link, index + 1))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PageBuild::PlannerFiles(Value::Array(files).to_string()))
}

/// The build of the code or link that the author gave, if the app can use it.
fn author_code(code: &str, game: Game) -> Option<PageBuild> {
    if let Ok(Some(BuildLink {
        site,
        source: BuildLinkSource::Code(url),
        ..
    })) = find_build_link(code, game)
    {
        return Some(PageBuild::CodeAt { site, url });
    }
    matches!(check_build_input(code, game), BuildInputKind::Code)
        .then(|| PageBuild::Code(code.to_owned()))
}

/// The fields that find the code of a page and, in `PoE` 2, its variants.
fn page_fields(page: &MobalyticsPage) -> String {
    let variants = match page.game {
        Game::Poe1 => "",
        Game::Poe2 => "buildVariants { values { id } }",
    };
    format!(
        "page: userGeneratedDocumentBySlug(input: {{ slug: {}, type: \"builds\" }}) \
         {{ error data {{ id data {{ pobCode {variants} }} }} }}",
        json!(page.slug)
    )
}

/// The fields that make the planner file of each variant.
fn file_fields(id: &str, variants: &[&str]) -> String {
    let field = |(index, variant): (usize, &&str)| {
        format!(
            "{}: userGeneratedDocumentById(input: {{ id: {} }}) \
             {{ error data {{ exportToGame(variantId: {}) }} }}",
            file_name(index),
            json!(id),
            json!(variant)
        )
    };
    let fields: Vec<_> = variants.iter().enumerate().map(field).collect();
    fields.join(" ")
}

/// The name of a planner file in the request and the answer.
fn file_name(index: usize) -> String {
    format!("file{index}")
}

/// The documents of an answer.
fn documents(answer: Answer, root: &str) -> Result<Value, TransferError> {
    if answer.status != 200 {
        return Err(TransferError::Status(answer.status));
    }
    let mut answer: Value =
        serde_json::from_str(&read_text(answer.body)?).map_err(TransferError::InvalidAnswer)?;
    if let Some(error) = answer["errors"].get(0) {
        let message = error["message"].as_str().unwrap_or("unknown error");
        return Err(site_error(message));
    }
    let documents = answer.pointer_mut(&format!("/data/{root}/documents"));
    documents.map(Value::take).ok_or(TransferError::NoBuildData)
}

/// An error with the start of the message of the site.
fn site_error(message: &str) -> TransferError {
    TransferError::Site(message.chars().take(MESSAGE_LENGTH).collect())
}

/// The data of a document. The API reports a missing document in the document itself.
fn document(found: &Value) -> Result<&Value, TransferError> {
    match found["error"].as_str() {
        Some("NOT_FOUND") => Err(TransferError::BuildMissing),
        Some(error) => Err(site_error(error)),
        None => Ok(&found["data"]),
    }
}

/// The planner file of variant `number`, with the address of the page.
fn planner_file(found: &Value, link: &str, number: usize) -> Result<Value, TransferError> {
    let text = document(found)?["exportToGame"].as_str();
    let mut file: Value = text
        .and_then(|text| serde_json::from_str(text).ok())
        .filter(Value::is_object)
        .ok_or(TransferError::Variant(number))?;
    if file["link"].is_null() {
        file["link"] = json!(link);
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "https://mobalytics.gg/poe-2/builds/ice-monk";

    fn answer(status: u16, body: &Value) -> Answer {
        Answer {
            status,
            headers: Vec::new(),
            body: Box::new(std::io::Cursor::new(body.to_string().into_bytes())),
        }
    }

    fn page_answer(code: &Value, variants: &[&str]) -> Value {
        let variants: Vec<_> = variants.iter().map(|id| json!({ "id": id })).collect();
        json!({"data": {"poe2": {"documents": {"page": {"error": null, "data": {
            "id": "a\"b", "data": {"pobCode": code, "buildVariants": {"values": variants}},
        }}}}}})
    }

    /// Reads a `PoE` 2 page of a site that sends `answers`. Also returns the queries.
    fn download(answers: Vec<Answer>) -> (Result<PageBuild, TransferError>, Vec<String>) {
        let page = MobalyticsPage {
            game: Game::Poe2,
            slug: "ice-monk".to_owned(),
        };
        let mut answers = answers.into_iter();
        let mut queries = Vec::new();
        let result = download_page(&page, LINK, |request, _| {
            if let Request::PostJson { url, body } = request {
                assert_eq!(url, "https://mobalytics.gg/api/poe-2/v1/graphql/query");
                queries.push(body.to_owned());
            }
            answers.next().ok_or(TransferError::Empty)
        });
        (result, queries)
    }

    #[test]
    fn a_page_with_a_build_code_or_link_needs_one_request() -> Result<(), Box<dyn std::error::Error>>
    {
        let code = pob_core::codec::encode_share_code("<PathOfBuilding2/>")?;
        let cases = [
            (
                "https://pobb.in/abc",
                PageBuild::CodeAt {
                    site: "pobb.in",
                    url: "https://pobb.in/pob/abc".to_owned(),
                },
            ),
            (code.as_str(), PageBuild::Code(code.clone())),
        ];
        for (code, expected) in cases {
            let (result, queries) = download(vec![answer(200, &page_answer(&json!(code), &["1"]))]);
            assert_eq!(result?, expected);
            assert_eq!(queries.len(), 1);
            assert!(queries[0].contains("ice-monk"), "{queries:?}");
        }
        Ok(())
    }

    #[test]
    fn a_page_without_a_usable_code_gives_the_planner_file_of_each_variant()
    -> Result<(), Box<dyn std::error::Error>> {
        for code in [json!(null), json!("https://example.com/video"), json!(LINK)] {
            let files = json!({"data": {"poe2": {"documents": {
                "file0": {"error": null, "data": {"exportToGame": "{\"name\":\"A\",\"link\":null}"}},
                "file1": {"error": null, "data": {"exportToGame": "{\"name\":\"B\",\"link\":\"x\"}"}},
            }}}});
            let (result, queries) = download(vec![
                answer(200, &page_answer(&code, &["1", "2"])),
                answer(200, &files),
            ]);
            let PageBuild::PlannerFiles(text) = result? else {
                return Err("expected planner files".into());
            };
            assert_eq!(
                serde_json::from_str::<Value>(&text)?,
                json!([{"name": "A", "link": LINK}, {"name": "B", "link": "x"}])
            );
            assert_eq!(queries.len(), 2);
            let query: Value = serde_json::from_str(&queries[1])?;
            let query = query["query"].as_str().ok_or("no query")?;
            assert!(query.contains(r#"id: "a\"b""#), "{query}");
        }
        Ok(())
    }

    #[test]
    fn a_long_message_of_the_site_is_cut() {
        let failed = json!({"errors": [{"message": "é".repeat(5000)}]});
        let (result, _) = download(vec![answer(200, &failed)]);
        assert!(
            matches!(result, Err(TransferError::Site(text)) if text.chars().count() == MESSAGE_LENGTH)
        );
    }

    #[test]
    fn tells_why_a_page_has_no_build() {
        let missing = json!({"data": {"poe2": {"documents": {"page": {"error": "NOT_FOUND"}}}}});
        let failed = json!({"errors": [{"message": "bad query"}], "data": null});
        let file = json!({"data": {"poe2": {"documents": {"file0": {"error": null,
            "data": {"exportToGame": null}}}}}});
        let page = |variants: &[&str]| answer(200, &page_answer(&json!(null), variants));
        let cases = [
            (vec![answer(200, &missing)], "build not found"),
            (vec![answer(200, &failed)], "bad query"),
            (vec![answer(403, &json!(null))], "HTTP 403"),
            (vec![page(&[])], "no build code"),
            (vec![answer(200, &json!([]))], "no build code"),
            (
                vec![answer(200, &json!({"data": {"poe2": "x"}}))],
                "no build code",
            ),
            (
                vec![page(&["1"]), answer(200, &json!({"data": []}))],
                "no build code",
            ),
            (vec![page(&["1"]), answer(200, &file)], "variant 1"),
        ];
        for (answers, expected) in cases {
            let (result, _) = download(answers);
            let message = result.map_or_else(|err| err.to_string(), |_| String::new());
            assert!(message.contains(expected), "{expected}: {message}");
        }
    }
}
