use super::*;

pub(super) const MAPS: &str = "https://modifyapp.com/rocket-league/maps";

fn valid_slug(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

pub(super) fn download_link(html: &str) -> Option<String> {
    html.split("href=\"/api/v2/files/")
        .skip(1)
        .find_map(|link| {
            let path = link.split_once('"')?.0;
            let id = path.strip_suffix("/download")?;
            valid_slug(id).then(|| format!("https://modifyapp.com/api/v2/files/{id}/download"))
        })
}

pub(super) fn parse_modify(html: &str) -> (usize, Vec<OnlineWorkshopItem>) {
    // The only pagination links are Previous & Next. The total lives in the nav text.
    let pages = html
        .split_once("aria-label=\"Pages\"")
        .and_then(|(_, nav)| nav.split_once("</nav>"))
        .map(|(nav, _)| strip_html_tags(nav))
        .and_then(|nav| {
            nav.split_once(" of ")?
                .1
                .trim()
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse()
                .ok()
        })
        .unwrap_or(1usize)
        .clamp(1, 60);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for piece in html.split("href=\"/rocket-league/maps/").skip(1) {
        let Some((slug, tail)) = piece.split_once('"') else {
            continue;
        };
        if !valid_slug(slug) {
            continue;
        }
        let Some((card, _)) = tail.split_once("</a>") else {
            continue;
        };
        let Some((_, heading)) = card.split_once("<h3") else {
            continue;
        };
        let Some((heading, rest)) = heading.split_once("</h3>") else {
            continue;
        };
        let Some((_, title)) = heading.split_once('>') else {
            continue;
        };
        let name = strip_html_tags(title);
        if name.is_empty() || !seen.insert(slug) {
            continue;
        }
        // The first paragraph is an author badge, the second is the summary.
        let short_desc = rest
            .split("<p ")
            .skip(1)
            .find_map(|p| {
                let (attrs, text) = p.split_once('>')?;
                if !attrs.contains("line-clamp-") {
                    return None;
                }
                Some(
                    strip_html_tags(text.split_once("</p>")?.0)
                        .chars()
                        .take(160)
                        .collect(),
                )
            })
            .unwrap_or_default();
        let thumb_url = card
            .split_once("src=\"")
            .and_then(|(_, s)| s.split_once('"'))
            .map(|(src, _)| src)
            .filter(|s| s.starts_with("https://cdn.modifyapp.com/"))
            .map(unescape_html_basic);
        items.push(OnlineWorkshopItem {
            name,
            short_desc,
            thumb_url,
            download_url: format!("{MAPS}/{slug}"),
            downloads: 0,
            likes: 0,
            source: "Modify".into(),
            direct_download: true,
        });
    }
    (pages, items)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modify_uses_page_count_and_collects_valid_map_cards_only() {
        let html = r#"<a href="/rocket-league/maps/no-title">Back</a>
        <a href="/rocket-league/maps/a1-rings"><img src="https://cdn.modifyapp.com/test.jpg"/>
        <h3 class="name">Rings &amp; More</h3><p class="user">User</p><p class="line-clamp-2">Fun tricks</p></a>
        <a href="/rocket-league/maps/a1-rings"><h3>Repeat</h3></a>
        <a href="/rocket-league/maps/../bad"><h3>Bad</h3></a>
        <nav aria-label="Pages"><span>Page <!-- -->1<!-- --> of <!-- -->16</span>
        <a href="/rocket-league/maps?page=2">Next</a></nav>"#;
        let (pages, items) = parse_bakkesplugins_maps_html(html);
        assert_eq!(pages, 16);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Rings & More");
        assert_eq!(items[0].short_desc, "Fun tricks");
        assert_eq!(
            items[0].thumb_url.as_deref(),
            Some("https://cdn.modifyapp.com/test.jpg")
        );
        assert_eq!(items[0].download_url, format!("{MAPS}/a1-rings"));
        assert!(items[0].direct_download);
    }

    #[test]
    fn modify_uses_the_primary_public_file_link() {
        let html = r#"<a href="/api/v2/files/../../elsewhere/download"></a>
        <a href="/api/v2/files/abc1/download" download="">Download</a>
        <a href="/api/v2/files/old/download">old</a>"#;
        assert_eq!(
            extract_bakkesplugins_download_url(html).as_deref(),
            Some("https://modifyapp.com/api/v2/files/abc1/download")
        );
        assert!(download_link(r#"<a href="/api/v2/files/abc/download?x=3">"#).is_none());
    }
}
