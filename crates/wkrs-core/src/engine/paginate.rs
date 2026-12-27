use std::sync::Arc;

use tracing::debug;

use crate::engine::{
    DisplayItem, DisplayList, HeadingAnchor, PageSlice, PaginatedDocument, RepeatingHeader,
};
use crate::pipeline::toc::HeadingEntry;

/// Splits an unpaginated [`DisplayList`] into physical [`PageSlice`]s while:
/// - Honoring explicit CSS `break-before: page` / `page-break-before: always` breaks,
/// - Preventing text lines and atomic blocks (`tr`/`thead`/`td`/`th`/headings/`break-inside: avoid`)
///   from being cut in half across page boundaries,
/// - Attaching repeating `<thead>` headers onto table continuation pages, and
/// - Mapping `h1~h3` heading anchors to their 1-based physical page numbers.
pub fn paginate_display_list(
    display_list: DisplayList,
    content_height_pt: f32,
) -> PaginatedDocument {
    let pages = compute_page_slices_with_headings(
        &display_list.items,
        &display_list.keep_together,
        &display_list.page_breaks,
        &display_list.repeating_headers,
        &display_list.headings,
        display_list.total_height_pt,
        content_height_pt,
    );
    let headings = map_headings_to_pages(display_list.headings, &pages);

    debug!(
        pages = pages.len(),
        headings = headings.len(),
        total_height_pt = display_list.total_height_pt,
        "paginated display list"
    );

    PaginatedDocument {
        items: Arc::new(display_list.items),
        pages,
        title: display_list.title,
        headings,
    }
}

/// Computes non-overlapping vertical page slices `[start_y, end_y)` in PDF points.
pub fn compute_page_slices(
    items: &[DisplayItem],
    keep_together: &[(f32, f32)],
    page_breaks: &[f32],
    repeating_headers: &[RepeatingHeader],
    total_height_pt: f32,
    content_height_pt: f32,
) -> Vec<PageSlice> {
    compute_page_slices_with_headings(
        items,
        keep_together,
        page_breaks,
        repeating_headers,
        &[],
        total_height_pt,
        content_height_pt,
    )
}

/// Same as [`compute_page_slices`], plus orphan-heading avoidance so `h1`..=`h3` headings
/// do not sit alone at the very bottom of a page when the following content spills over.
pub fn compute_page_slices_with_headings(
    items: &[DisplayItem],
    keep_together: &[(f32, f32)],
    page_breaks: &[f32],
    repeating_headers: &[RepeatingHeader],
    headings: &[HeadingAnchor],
    total_height_pt: f32,
    content_height_pt: f32,
) -> Vec<PageSlice> {
    let safe_page_h = content_height_pt.max(72.0);
    let mut sorted_breaks = page_breaks.to_vec();
    sorted_breaks.sort_by(|a, b| a.total_cmp(b));

    let mut pages = Vec::new();
    let mut current_y = 0.0_f32;
    let min_advance = (safe_page_h * 0.18).max(24.0);
    let max_atomic_h = safe_page_h * 0.5;

    while current_y < total_height_pt - 0.5 {
        // Check whether this page continues a table whose `<thead>` was already rendered earlier.
        let repeated_header = repeating_headers
            .iter()
            .find(|rh| {
                current_y > rh.header_bottom + 0.5
                    && current_y < rh.table_bottom - 2.0
                    && rh.height() > 1.0
                    && rh.height() < safe_page_h * 0.35
            })
            .cloned();

        let reserved_h = repeated_header
            .as_ref()
            .map(RepeatingHeader::height)
            .unwrap_or(0.0);
        let available_h = (safe_page_h - reserved_h).max(48.0);
        let max_end = current_y + available_h;

        // Honor any forced page break (`break-before: page`) strictly inside `(current_y + 1, max_end)`.
        if let Some(&forced_y) = sorted_breaks
            .iter()
            .find(|&&b| b > current_y + 1.0 && b < max_end - 0.5)
        {
            pages.push(PageSlice {
                start_y: current_y,
                end_y: forced_y,
                repeated_header,
            });
            current_y = forced_y;
            continue;
        }

        if max_end >= total_height_pt - 0.5 {
            pages.push(PageSlice {
                start_y: current_y,
                end_y: total_height_pt,
                repeated_header,
            });
            break;
        }

        // Pull the page break up to avoid splitting atomic blocks (e.g. table rows)
        // or individual text lines across `max_end`.
        let mut adjusted_end = max_end;
        for &(top, bottom) in keep_together {
            let block_h = bottom - top;
            if block_h <= max_atomic_h
                && top < adjusted_end
                && bottom > adjusted_end
                && top > current_y + min_advance
            {
                adjusted_end = adjusted_end.min(top);
            }
        }
        for item in items {
            match item {
                DisplayItem::GlyphRun {
                    line_top,
                    line_bottom,
                    ..
                } if *line_top < adjusted_end
                    && *line_bottom > adjusted_end
                    && *line_top > current_y + min_advance =>
                {
                    adjusted_end = adjusted_end.min(*line_top);
                }
                DisplayItem::Image { y, h, .. } | DisplayItem::Svg { y, h, .. }
                    if *h <= safe_page_h * 0.85
                        && *y < adjusted_end
                        && *y + *h > adjusted_end
                        && *y > current_y + min_advance =>
                {
                    adjusted_end = adjusted_end.min(*y);
                }
                _ => {}
            }
        }

        // Heading orphan protection: if an h1~h3 lands near the bottom of the page with
        // less than ~48pt remaining below its anchor (not enough room for a lead-in line/paragraph),
        // pull the break up so the heading starts cleanly at the top of the next page.
        const MIN_CONTENT_AFTER_HEADING: f32 = 48.0;
        for h in headings {
            if h.y_pt > current_y + min_advance
                && h.y_pt < adjusted_end
                && (adjusted_end - h.y_pt) < MIN_CONTENT_AFTER_HEADING
            {
                adjusted_end = adjusted_end.min(h.y_pt);
            }
        }

        if adjusted_end <= current_y + 1.0 {
            adjusted_end = max_end;
        }

        pages.push(PageSlice {
            start_y: current_y,
            end_y: adjusted_end,
            repeated_header,
        });
        current_y = adjusted_end;
    }

    if pages.is_empty() {
        pages.push(PageSlice {
            start_y: 0.0,
            end_y: safe_page_h,
            repeated_header: None,
        });
    }

    pages
}

fn map_headings_to_pages(anchors: Vec<HeadingAnchor>, pages: &[PageSlice]) -> Vec<HeadingEntry> {
    anchors
        .into_iter()
        .map(|anchor| {
            let page_idx = pages
                .iter()
                .position(|slice| anchor.y_pt >= slice.start_y - 0.5 && anchor.y_pt < slice.end_y)
                .unwrap_or_else(|| pages.len().saturating_sub(1));
            let header_offset = pages[page_idx]
                .repeated_header
                .as_ref()
                .map(RepeatingHeader::height)
                .unwrap_or(0.0);
            let local_y = (anchor.y_pt - pages[page_idx].start_y + header_offset)
                .max(0.0)
                .round() as i32;
            HeadingEntry {
                level: anchor.level,
                title: anchor.title,
                page: page_idx + 1,
                y_pt: local_y,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::engine::{FontHandle, Rgba};

    fn dummy_line(line_top: f32, line_bottom: f32) -> DisplayItem {
        DisplayItem::GlyphRun {
            x: 0.0,
            y_baseline: line_bottom - 2.0,
            line_top,
            line_bottom,
            font: FontHandle {
                blob_id: 1,
                data: Arc::new(Vec::new()),
                index: 0,
            },
            font_size: 12.0,
            color: Rgba::BLACK,
            text: Arc::from("sample"),
            glyphs: Vec::new(),
        }
    }

    #[test]
    fn avoids_slicing_text_line_across_page_boundary() {
        let items = vec![dummy_line(92.0, 108.0), dummy_line(110.0, 126.0)];
        let pages = compute_page_slices(&items, &[], &[], &[], 180.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].start_y, 0.0);
        assert_eq!(pages[0].end_y, 92.0);
        assert_eq!(pages[1].start_y, 92.0);
        assert_eq!(pages[1].end_y, 180.0);
    }

    #[test]
    fn honors_forced_page_breaks() {
        let pages = compute_page_slices(&[], &[], &[60.0], &[], 150.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].end_y, 60.0);
        assert_eq!(pages[1].start_y, 60.0);
    }

    #[test]
    fn attaches_repeating_table_header_on_continuation_page() {
        let rh = RepeatingHeader {
            table_top: 20.0,
            table_bottom: 180.0,
            header_top: 20.0,
            header_bottom: 40.0,
            items: vec![dummy_line(22.0, 36.0)],
        };
        let pages = compute_page_slices(&[], &[], &[], &[rh], 180.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert!(pages[0].repeated_header.is_none());
        assert!(pages[1].repeated_header.is_some());
    }

    #[test]
    fn avoids_slicing_image_across_page_boundary() {
        let img = DisplayItem::Image {
            x: 0.0,
            y: 80.0,
            w: 120.0,
            h: 40.0,
            radii: [0.0; 4],
            data: Arc::new(Vec::new()),
            format: crate::engine::ImageFormat::Png,
            intrinsic_size: (120, 40),
            object_fit: crate::engine::ImageFit::Contain,
        };
        let pages = compute_page_slices(&[img], &[], &[], &[], 150.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].end_y, 80.0);
        assert_eq!(pages[1].start_y, 80.0);
    }

    #[test]
    fn maps_headings_to_physical_page_numbers() {
        let dl = DisplayList {
            items: vec![dummy_line(92.0, 108.0)],
            total_height_pt: 220.0,
            title: Some("Test".into()),
            headings: vec![
                HeadingAnchor {
                    level: 1,
                    title: "Intro".into(),
                    y_pt: 10.0,
                },
                HeadingAnchor {
                    level: 2,
                    title: "Details".into(),
                    y_pt: 120.0,
                },
            ],
            keep_together: Vec::new(),
            page_breaks: Vec::new(),
            repeating_headers: Vec::new(),
        };
        let paginated = paginate_display_list(dl, 100.0);
        assert_eq!(paginated.headings[0].page, 1);
        assert_eq!(paginated.headings[1].page, 2);
    }

    #[test]
    fn moves_orphaned_heading_to_next_page() {
        use crate::engine::Rgba;
        let headings = vec![HeadingAnchor {
            level: 2,
            title: "Orphaned Heading".into(),
            y_pt: 270.0,
        }];
        let items = vec![
            DisplayItem::FillRect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 260.0,
                radii: [0.0; 4],
                color: Rgba::BLACK,
            },
            DisplayItem::FillRect {
                x: 0.0,
                y: 295.0,
                w: 100.0,
                h: 80.0,
                radii: [0.0; 4],
                color: Rgba::BLACK,
            },
        ];
        let pages =
            compute_page_slices_with_headings(&items, &[], &[], &[], &headings, 420.0, 300.0);
        assert_eq!(pages.len(), 2);
        assert!(
            pages[0].end_y <= 270.5,
            "expected orphaned heading moved to page 2, got end_y={}",
            pages[0].end_y
        );
    }
}
