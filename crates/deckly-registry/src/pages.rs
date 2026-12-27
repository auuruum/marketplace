//! The web page of each plugin, `plugins/<id>/` on the site, where the button
//! "Install in Deckly" of a README leads.
//!
//! GitHub removes `deckly:` links from READMEs, so the button needs a page in
//! between. It is plain HTML without scripts: a page cannot find out which
//! plugin is wanted or whether Deckly is installed, so there is one page per
//! plugin and both ways are offered on it.
//!
//! The page of a listed plugin opens the link by itself, without a script, so
//! the button is one click for who has Deckly. A browser that finds no program
//! for the link stays on the page, which then says where to get Deckly.
//!
//! The pages are not signed and Deckly never reads them. A link names only a
//! plugin's ID; what Deckly then shows and installs comes from the signed
//! catalog. All texts are written by publishers, so everything is escaped.

use crate::read;
use deckly_catalog::limits::{MAX_CATALOG_BYTES, MAX_DETAILS_BYTES};
use deckly_catalog::{Badge, CATALOG_FILE, Catalog, Details, Image, Listing, Release};
use semver::Version;
use std::fs;
use std::path::Path;

/// The first Deckly that opens `deckly://install/` links.
const FIRST_DECKLY: Version = Version::new(0, 0, 7);
const ADDRESS: &str = "https://deckly-app.github.io/marketplace/";
const GET_DECKLY: &str = "https://github.com/deckly-app/Deckly#install";
const PLUGINS: &str = "plugins";
const BUTTONS: &str = "buttons";
const STYLE: &str = include_str!("pages/style.css");

/// The pictures for READMEs. They keep their addresses for good: READMEs of
/// other people refer to them.
const PICTURES: [(&str, &str); 4] = [
    (
        "install-in-deckly.svg",
        include_str!("pages/install-in-deckly.svg"),
    ),
    (
        "download-for-deckly.svg",
        include_str!("pages/download-for-deckly.svg"),
    ),
    (
        "download-for-deckly-dark.svg",
        include_str!("pages/download-for-deckly-dark.svg"),
    ),
    ("deckly.svg", include_str!("pages/deckly.svg")),
];

/// Writes the pages of all plugins in the `generated` catalog to `site`,
/// in place of those of the publication before, and returns their number.
/// The images they show have to be in `site` already.
pub fn write(generated: &Path, site: &Path) -> Result<usize, String> {
    let fail = |path: &Path, e: String| format!("{}: {e}", path.display());
    let path = generated.join(CATALOG_FILE);
    let bytes = read::file(&path, MAX_CATALOG_BYTES).map_err(|e| fail(&path, e))?;
    let catalog = Catalog::parse(&bytes)?;
    // Everything is read and made before the site changes.
    let mut pages = Vec::new();
    for (listing, standing) in all(&catalog) {
        let Some(release) = listing.releases.iter().max_by_key(|r| &r.version) else {
            continue;
        };
        let path = generated.join(release.details.details_path());
        let bytes = read::file(&path, MAX_DETAILS_BYTES).map_err(|e| fail(&path, e))?;
        let details: Details =
            serde_json::from_slice(&bytes).map_err(|e| fail(&path, e.to_string()))?;
        let picture = details.banner.as_ref().or(details.screenshots.first());
        pages.push((&listing.id, page(listing, release, picture, standing)));
    }

    read::folder(site).map_err(|e| fail(site, e))?;
    for name in [PLUGINS, BUTTONS] {
        let dir = site.join(name);
        if fs::symlink_metadata(&dir).is_ok() {
            read::folder(&dir).map_err(|e| fail(&dir, e))?;
            fs::remove_dir_all(&dir).map_err(|e| fail(&dir, e.to_string()))?;
        }
        fs::create_dir(&dir).map_err(|e| fail(&dir, e.to_string()))?;
    }
    for (id, html) in &pages {
        // The catalog was checked: an ID is one plain folder name.
        let dir = site.join(PLUGINS).join(id);
        fs::create_dir(&dir)
            .and_then(|()| fs::write(dir.join("index.html"), html))
            .map_err(|e| fail(&dir, e.to_string()))?;
    }
    for (name, svg) in PICTURES {
        let path = site.join(BUTTONS).join(name);
        fs::write(&path, svg).map_err(|e| fail(&path, e.to_string()))?;
    }
    Ok(pages.len())
}

/// What the maintainers decided about a plugin.
enum Standing<'a> {
    Listed,
    /// Shown in Deckly, but not to be installed now, and why.
    Suspended(&'a str),
    /// No new installs, and why.
    Unlisted(&'a str),
}

fn all(catalog: &Catalog) -> impl Iterator<Item = (&Listing, Standing<'_>)> {
    let listed = catalog.listings.iter().map(|l| (l, Standing::Listed));
    let suspended = catalog.suspended.iter();
    let unlisted = catalog.unlisted.iter();
    listed
        .chain(suspended.map(|w| (&w.listing, Standing::Suspended(&w.reason))))
        .chain(unlisted.map(|w| (&w.listing, Standing::Unlisted(&w.reason))))
}

fn page(
    listing: &Listing,
    release: &Release,
    picture: Option<&Image>,
    standing: Standing,
) -> String {
    let id = escape(&listing.id);
    let name = escape(&release.name);
    let sentence = escape(&release.summary);
    let publisher = escape(&listing.publisher.name);
    let badge = match listing.badge {
        Badge::Deckly => "Deckly plugin",
        Badge::Community => "Community plugin",
    };
    let image = |image: &Image| format!("../../{}", image.path());
    let picture = picture.map_or_else(String::new, |p| {
        format!(
            "<img class=\"picture\" src=\"{}\" width=\"{}\" height=\"{}\" alt=\"{name} on the keys\">\n",
            image(p),
            p.width,
            p.height
        )
    });
    let note = |text: String| format!("<p class=\"note\">{text}</p>\n");
    let (note, open) = match &standing {
        Standing::Listed => (String::new(), true),
        Standing::Suspended(why) => (
            note(format!(
                "The maintainers paused this plugin, so it cannot be installed now: {}",
                escape(why)
            )),
            true,
        ),
        Standing::Unlisted(why) => (
            note(format!(
                "This plugin is not in the Marketplace any more: {}",
                escape(why)
            )),
            false,
        ),
    };
    let refresh = match standing {
        Standing::Listed => {
            format!("<meta http-equiv=\"refresh\" content=\"0; url=deckly://install/{id}\">\n")
        }
        // There is something to read first, and nothing to install.
        Standing::Suspended(_) | Standing::Unlisted(_) => String::new(),
    };
    let first = FIRST_DECKLY.max(release.deckly.min.clone());
    let (main, needs, author) = if open {
        (
            format!("<a class=\"button main\" href=\"deckly://install/{id}\">Open in Deckly</a>\n"),
            format!(
                "<p class=\"small\">Needs Deckly {first} or newer. Deckly shows the plugin, and \
                 nothing is installed until you press Install there.</p>\n"
            ),
            format!(
                "<details>\n<summary>The button for your README</summary>\n\
                 <code>{}</code>\n</details>\n",
                escape(&readme_line(&listing.id))
            ),
        )
    } else {
        Default::default()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
{refresh}<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<meta name="description" content="{sentence}">
<title>{name} for Deckly</title>
<link rel="icon" href="../../buttons/deckly.svg">
<style>
{STYLE}</style>
</head>
<body>
<main>
<a class="home" href="{GET_DECKLY}"><img src="../../buttons/deckly.svg" width="28" height="28" alt="">Deckly Marketplace</a>
<div class="card">
<div class="about">
<div class="head">
<img src="{icon}" width="64" height="64" alt="">
<div>
<h1>{name}</h1>
<p class="by">{badge} by {publisher}</p>
</div>
</div>
<p class="sentence">{sentence}</p>
{note}<div class="buttons">
{main}<a class="button" href="{GET_DECKLY}">Get Deckly</a>
</div>
{needs}</div>
{picture}</div>
{author}</main>
</body>
</html>
"#,
        icon = image(&release.icon),
    )
}

/// The line that an author pastes into a README.
fn readme_line(id: &str) -> String {
    format!(
        "[![Install in Deckly]({ADDRESS}{BUTTONS}/install-in-deckly.svg)]({ADDRESS}{PLUGINS}/{id}/)"
    )
}

/// Text for HTML, also inside quotes.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_cannot_become_markup() {
        assert_eq!(
            escape("<script>\"&'\n</script>"),
            "&lt;script&gt;&quot;&amp;&#39; &lt;/script&gt;"
        );
    }

    #[test]
    fn pictures_need_nothing_from_outside() {
        for (name, svg) in PICTURES {
            assert!(svg.starts_with("<svg "), "{name}");
            for outside in ["<text", "<script", "href", "url(", "font"] {
                assert!(!svg.contains(outside), "{name} has {outside}");
            }
        }
    }
}
