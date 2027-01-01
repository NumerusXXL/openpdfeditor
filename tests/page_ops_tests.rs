use openpdfeditor::engine::annot_reader::read_annotations;
use openpdfeditor::engine::exporter::{build_export_bytes, export_notes_markdown, extract_selected_pages};
use openpdfeditor::engine::pdfium_backend::{init_pdfium, read_page_entries};
use openpdfeditor::engine::sample_pdf::{create_blank_page_pdf, generate_sample_lecture_pdf};
use openpdfeditor::model::{
    Annotation, AnnotationKind, BlankPageStyle, DocumentState, EditCommand, MergedSource,
    StudyColor,
};
use openpdfeditor::worker::default_blank_page;

#[test]
fn page_ops_undo_redo_and_export() {
    let pdfium = init_pdfium().expect("PDFium required");
    let base_bytes = generate_sample_lecture_pdf();
    let doc_p = pdfium.load_pdf_from_byte_vec(base_bytes.clone(), None).unwrap();
    let pages = read_page_entries(&doc_p, 1, None);
    assert_eq!(pages.len(), 3);

    let mut state = DocumentState::new(
        1,
        "CS201.pdf".into(),
        None,
        base_bytes.clone(),
        base_bytes.clone(),
        pages,
        Vec::new(),
        Vec::new(),
    );

    // Add an annotation on page 1 (index 0)
    let mut ann = Annotation::new(
        0,
        AnnotationKind::StickyNote {
            pos: openpdfeditor::engine::coords::PdfPoint::new(100.0, 200.0),
        },
        StudyColor::Yellow.rgb(),
    );
    ann.comment = "Check proof before exam".into();
    ann.quoted_text = "Theorem 7.2".into();
    state.execute(EditCommand::AddAnnotation(ann));

    // Rotate page 0 by 90 degrees
    state.execute(EditCommand::RotatePage {
        page_index: 0,
        delta_deg: 90,
    });
    assert_eq!(state.pages[0].display_rotation(), 90);
    assert!(state.structural_dirty);

    // Insert a lined note page right after page 0
    let blank_id = state.alloc_page_id();
    let lined_page = default_blank_page(blank_id, BlankPageStyle::Lined, 595.28, 841.89);
    state.execute(EditCommand::InsertPage {
        page_index: 1,
        page: lined_page,
    });
    assert_eq!(state.pages.len(), 4);

    // Reorder page 0 to index 2 — annotation must follow it to index 2!
    state.execute(EditCommand::ReorderPages { from: 0, to: 2 });
    assert_eq!(state.annotations[0].page_index, 2);

    // Undo reorder — annotation returns to index 0
    assert!(state.undo());
    assert_eq!(state.annotations[0].page_index, 0);

    // Redo reorder
    assert!(state.redo());
    assert_eq!(state.annotations[0].page_index, 2);

    // Merge a 1-page grid PDF at end
    let grid_bytes = create_blank_page_pdf(595.28, 841.89, BlankPageStyle::Grid);
    let grid_doc = pdfium.load_pdf_from_byte_vec(grid_bytes.clone(), None).unwrap();
    let merged_pages = read_page_entries(&grid_doc, state.next_page_id, Some(42));
    state.next_page_id += merged_pages.len() as u64;
    state.merged_sources.push(MergedSource {
        id: 42,
        bytes: std::sync::Arc::new(grid_bytes.clone()),
        display_bytes: std::sync::Arc::new(grid_bytes),
    });
    state.execute(EditCommand::InsertMergedPages {
        insert_at: state.pages.len(),
        pages: merged_pages,
    });
    assert_eq!(state.pages.len(), 5);

    // Export assembled PDF and reload with PDFium + lopdf
    let out = build_export_bytes(
        Some(&pdfium),
        &state.original_bytes,
        &state.merged_sources,
        &state.pages,
        &state.annotations,
        state.structural_dirty,
    )
    .expect("Structural export should succeed");

    let reloaded = pdfium.load_pdf_from_byte_vec(out.clone(), None).unwrap();
    assert_eq!(reloaded.pages().len(), 5);
    let parsed_anns = read_annotations(&out);
    assert_eq!(parsed_anns.len(), 1);
    assert_eq!(parsed_anns[0].page_index, 2);

    // Extract just page 2 (the annotated rotated page)
    let extracted = extract_selected_pages(&pdfium, &state, &[2]).unwrap();
    let ex_doc = pdfium.load_pdf_from_byte_vec(extracted.clone(), None).unwrap();
    assert_eq!(ex_doc.pages().len(), 1);
    let ex_anns = read_annotations(&extracted);
    assert_eq!(ex_anns.len(), 1);
    assert_eq!(ex_anns[0].page_index, 0);

    // Markdown export contains quote & comment
    let md = export_notes_markdown(&state);
    assert!(md.contains("Theorem 7.2"));
    assert!(md.contains("Check proof before exam"));
    assert!(md.contains("## Page 3"));
}
