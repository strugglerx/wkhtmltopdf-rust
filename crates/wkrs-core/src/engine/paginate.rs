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
    mut display_list: DisplayList,
    content_height_pt: f32,
) -> PaginatedDocument {
    fit_oversized_media_to_page(&mut display_list, content_height_pt.max(72.0));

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

/// Scales any single `Image` or `Svg` taller than `95%` of the page content height down
/// proportionally (horizontally centered inside its original box) so tall posters/banners
/// fit intact on a single page instead of being sliced across multiple pages. Shifts
/// strictly-following items, headings, page breaks, and table headers upward to close the gap.
/// Not called by `render_long_image_pdf`, so `--long-image` preserves native height.
fn fit_oversized_media_to_page(display_list: &mut DisplayList, safe_page_h: f32) {
    let max_media_h = safe_page_h * 0.95;

    let mut oversized_indices: Vec<(f32, usize)> = display_list
        .items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| match item {
            DisplayItem::Image { y, h, .. } | DisplayItem::Svg { y, h, .. }
                if *h > max_media_h && *h > 1.0 =>
            {
                Some((*y, idx))
            }
            _ => None,
        })
        .collect();

    if oversized_indices.is_empty() {
        return;
    }

    oversized_indices.sort_by(|a, b| a.0.total_cmp(&b.0));

    for (_, target_idx) in oversized_indices {
        let (orig_x, orig_y, orig_w, orig_h) = match &display_list.items[target_idx] {
            DisplayItem::Image { x, y, w, h, .. } | DisplayItem::Svg { x, y, w, h, .. } => {
                (*x, *y, *w, *h)
            }
            _ => continue,
        };
        if orig_h <= max_media_h || orig_h <= 1.0 {
            continue;
        }

        let scale = max_media_h / orig_h;
        let new_h = max_media_h;
        let new_w = orig_w * scale;
        let new_x = orig_x + (orig_w - new_w) * 0.5;
        let old_bottom = orig_y + orig_h;
        let delta = orig_h - new_h;

        match &mut display_list.items[target_idx] {
            DisplayItem::Image { x, w, h, .. } | DisplayItem::Svg { x, w, h, .. } => {
                *x = new_x;
                *w = new_w;
                *h = new_h;
            }
            _ => {}
        }

        for (idx, item) in display_list.items.iter_mut().enumerate() {
            if idx == target_idx {
                continue;
            }
            match item {
                DisplayItem::FillRect { y, h, .. }
                | DisplayItem::BoxShadow { y, h, .. }
                | DisplayItem::LinearGradientRect { y, h, .. }
                | DisplayItem::Border { y, h, .. }
                | DisplayItem::PushClip { y, h, .. }
                | DisplayItem::LinkAnnotation { y, h, .. } => {
                    if *y <= orig_y + 1.0 && *y + *h >= old_bottom - 1.0 {
                        *h = (*h - delta).max(0.0);
                    } else if *y >= old_bottom - 1.0 {
                        *y -= delta;
                    }
                }
                DisplayItem::PopClip => {}
                DisplayItem::Image { y, .. } | DisplayItem::Svg { y, .. }
                    if *y >= old_bottom - 1.0 =>
                {
                    *y -= delta;
                }
                DisplayItem::GlyphRun {
                    y_baseline,
                    line_top,
                    line_bottom,
                    ..
                } if *line_top >= old_bottom - 1.0 => {
                    *y_baseline -= delta;
                    *line_top -= delta;
                    *line_bottom -= delta;
                }
                _ => {}
            }
        }

        for heading in &mut display_list.headings {
            if heading.y_pt >= old_bottom - 1.0 {
                heading.y_pt = (heading.y_pt - delta).max(0.0);
            }
        }
        for brk in &mut display_list.page_breaks {
            if *brk >= old_bottom - 1.0 {
                *brk = (*brk - delta).max(0.0);
            }
        }
        for (top, bottom) in &mut display_list.keep_together {
            if *top <= orig_y + 1.0 && *bottom >= old_bottom - 1.0 {
                *bottom = (*bottom - delta).max(*top);
            } else if *top >= old_bottom - 1.0 {
                *top -= delta;
                *bottom -= delta;
            }
        }
        for rh in &mut display_list.repeating_headers {
            if rh.table_top >= old_bottom - 1.0 {
                rh.table_top -= delta;
                rh.table_bottom -= delta;
                rh.header_top -= delta;
                rh.header_bottom -= delta;
                for item in &mut rh.items {
                    shift_item_y(item, -delta);
                }
            } else if rh.table_top <= orig_y + 1.0 && rh.table_bottom >= old_bottom - 1.0 {
                rh.table_bottom -= delta;
            }
        }
        display_list.total_height_pt = (display_list.total_height_pt - delta).max(0.0);
    }
}

fn shift_item_y(item: &mut DisplayItem, dy: f32) {
    match item {
        DisplayItem::FillRect { y, .. }
        | DisplayItem::BoxShadow { y, .. }
        | DisplayItem::LinearGradientRect { y, .. }
        | DisplayItem::Border { y, .. }
        | DisplayItem::Image { y, .. }
        | DisplayItem::Svg { y, .. }
        | DisplayItem::PushClip { y, .. }
        | DisplayItem::LinkAnnotation { y, .. } => {
            *y += dy;
        }
        DisplayItem::PopClip => {}
        DisplayItem::GlyphRun {
            y_baseline,
            line_top,
            line_bottom,
            ..
        } => {
            *y_baseline += dy;
            *line_top += dy;
            *line_bottom += dy;
        }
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
                    if *h <= available_h
                        && *y < adjusted_end
                        && *y + *h > adjusted_end
                        && *y
                            > if *h > available_h * 0.5 {
                                current_y + 1.0
                            } else {
                                current_y + min_advance
                            } =>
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
            decoration: None,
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

    #[test]
    fn scales_oversized_image_to_fit_single_page_without_slicing() {
        // Page content height = 400pt; tall image = 500pt starting at y = 320pt (bottom of page 1).
        let img = DisplayItem::Image {
            x: 0.0,
            y: 320.0,
            w: 250.0,
            h: 500.0,
            radii: [0.0; 4],
            data: Arc::new(Vec::new()),
            format: crate::engine::ImageFormat::Png,
            intrinsic_size: (250, 500),
            object_fit: crate::engine::ImageFit::Contain,
        };
        let caption = dummy_line(822.0, 837.0);
        let dl = DisplayList {
            items: vec![dummy_line(10.0, 26.0), img, caption],
            total_height_pt: 839.0,
            title: None,
            headings: vec![HeadingAnchor {
                level: 2,
                title: "After".into(),
                y_pt: 822.0,
            }],
            keep_together: Vec::new(),
            page_breaks: Vec::new(),
            repeating_headers: Vec::new(),
        };

        let paginated = paginate_display_list(dl, 400.0);
        assert_eq!(
            paginated.pages.len(),
            2,
            "expected oversized image pushed intact to page 2 with zero trailing sliver page, got {:?}",
            paginated.pages
        );
        assert!((paginated.pages[0].end_y - 320.0).abs() < 0.5);

        let DisplayItem::Image { x, y, w, h, .. } = &paginated.items[1] else {
            panic!("expected image at index 1");
        };
        assert!((*y - 320.0).abs() < 0.5);
        assert!((*h - 380.0).abs() < 0.5, "expected 95% of 400pt, got {h}");
        assert!(
            (*w - 190.0).abs() < 0.5,
            "expected aspect preserved, got {w}"
        );
        assert!((*x - 30.0).abs() < 0.5, "expected centered x=30, got {x}");

        // Caption below the image should be shifted up by 120pt (500 -> 380) and sit on page 2.
        let DisplayItem::GlyphRun { line_top, .. } = &paginated.items[2] else {
            panic!("expected caption at index 2");
        };
        assert!(
            (*line_top - 702.0).abs() < 0.5,
            "expected shifted line_top=702, got {line_top}"
        );
        assert_eq!(paginated.headings[0].page, 2);
    }
}
