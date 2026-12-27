//! The web pages of the plugins, next to a published catalog.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SKY: &str = "com.example.sky";

fn run(generated: &Path, site: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_deckly-registry"))
        .args([OsStr::new("pages"), generated.as_os_str(), site.as_os_str()])
        .output()
        .unwrap()
}

/// Generates the registry into `name` and writes its pages to the site.
fn pages(registry: &Registry, name: &str) -> PathBuf {
    registry.generate(name).success();
    let site = registry.out("site");
    fs::create_dir_all(&site).unwrap();
    let out = run(&registry.out(name), &site);
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{error}");
    site
}

fn page(site: &Path, id: &str) -> String {
    fs::read_to_string(site.join("plugins").join(id).join("index.html")).unwrap()
}

#[test]
fn every_listed_plugin_has_a_page_that_leads_to_deckly() {
    let registry = Registry::fixture();
    let site = pages(&registry, "generated");
    let mut ids = 0;
    for folder in fs::read_dir(registry.root().join("plugins")).unwrap() {
        let id = folder.unwrap().file_name().into_string().unwrap();
        let html = page(&site, &id);
        ids += 1;
        assert!(html.contains(&format!("href=\"deckly://install/{id}\"")));
        // One click in the README is enough for who has Deckly.
        assert!(html.contains(&format!("content=\"0; url=deckly://install/{id}\"")));
        for text in [
            ">Open in Deckly</a>",
            ">Get Deckly</a>",
            "Needs Deckly 0.0.",
            "/buttons/install-in-deckly.svg)]",
            &format!("/marketplace/plugins/{id}/)"),
        ] {
            assert!(html.contains(text), "{id}: no {text}");
        }
        // Nothing runs, and nothing comes from another site.
        assert!(!html.contains("<script") && !html.contains("javascript:"));
        for source in html.split(" src=\"").skip(1) {
            let source = source.split('"').next().unwrap();
            let path = source.strip_prefix("../../").unwrap();
            assert!(
                site.join(path).is_file() || registry.out("generated").join(path).is_file(),
                "{id}: {path}"
            );
        }
    }
    assert_eq!(ids, 3);
}

#[test]
fn pages_follow_the_catalog_and_leave_the_rest_alone() {
    let registry = Registry::fixture();
    let site = pages(&registry, "first");
    fs::create_dir(site.join("trust")).unwrap();
    fs::write(site.join("trust/timestamp.json"), "{}").unwrap();
    fs::remove_dir_all(registry.plugin("com.example.dice")).unwrap();
    pages(&registry, "second");
    assert!(!site.join("plugins/com.example.dice").exists());
    assert!(page(&site, SKY).contains("Open in Deckly"));
    assert_eq!(
        fs::read_to_string(site.join("trust/timestamp.json")).unwrap(),
        "{}"
    );
}

#[test]
fn a_withheld_plugin_says_why() {
    for (state, opens) in [("suspended", true), ("unlisted", false)] {
        let registry = Registry::fixture();
        let states = registry.plugin(SKY).join("states");
        fs::create_dir_all(&states).unwrap();
        let record = serde_json::json!({
            "id": SKY, "state": state, "change": "set", "account": 11,
            "at": "2026-02-01T10:00:00Z", "reason": "Checked <b>again</b>.",
        });
        fs::write(states.join("1.json"), record.to_string()).unwrap();
        let html = page(&pages(&registry, "generated"), SKY);
        assert!(
            html.contains("Checked &lt;b&gt;again&lt;/b&gt;."),
            "{state}"
        );
        assert_eq!(html.contains("deckly://install/"), opens, "{state}");
        assert!(!html.contains("http-equiv=\"refresh\""), "{state}");
        assert!(html.contains("Get Deckly"));
    }
}

#[test]
fn a_catalog_that_cannot_be_read_changes_nothing() {
    let registry = Registry::fixture();
    let site = pages(&registry, "generated");
    let before = tree(&site);
    let broken = registry.out("broken");
    registry.generate("broken").success();
    fs::remove_dir_all(broken.join("details")).unwrap();
    assert!(!run(&broken, &site).status.success());
    assert_eq!(tree(&site), before);
}

#[cfg(unix)]
#[test]
fn a_linked_folder_is_not_written_through() {
    let registry = Registry::fixture();
    registry.generate("generated").success();
    let (site, elsewhere) = (registry.out("site"), registry.out("elsewhere"));
    fs::create_dir(&site).unwrap();
    fs::create_dir(&elsewhere).unwrap();
    fs::write(elsewhere.join("kept"), "").unwrap();
    std::os::unix::fs::symlink(&elsewhere, site.join("plugins")).unwrap();
    assert!(!run(&registry.out("generated"), &site).status.success());
    assert!(elsewhere.join("kept").exists());
}
