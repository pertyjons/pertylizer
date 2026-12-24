//! The conversion report shown after a V1 import.
use super::*;
use crate::components::toolbar;

pub(in crate::app) fn report_view(
    ui: &Runtime,
    owner: &Rc<RefCell<Song>>,
    report: &synth_v1_import::conversion::report::ConversionReport,
) -> Result<Element, RuntimeError> {
    use synth_v1_import::conversion::report::{ConversionReport, ReportAction};
    const PAGE_SIZE: usize = 12;
    fn page_text(report: &ConversionReport, page: usize, total: usize) -> String {
        let mut text = format!("Page {} of {}", page + 1, total);
        for entry in report.entries().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
            let action = match entry.action() {
                ReportAction::Captured { .. } => "Captured".into(),
                ReportAction::SamplerResource { .. } => "Sampler resource".into(),
                ReportAction::DecodedSample { .. } => "Decoded sample".into(),
                ReportAction::ValueChange { reason, .. } => format!("Changed ({reason:?})"),
                ReportAction::Exact { .. } => "Exact".into(),
                ReportAction::Normalized { reason, .. } => format!("Normalized ({reason:?})"),
                ReportAction::Omitted { reason } => format!("Omitted ({reason:?})"),
                ReportAction::Unqualified { capability, .. } => {
                    format!("Unqualified ({})", capability.as_str())
                }
            };
            let path: String = entry.path().as_str().chars().take(180).collect();
            text.push_str(&format!("\n{action}  {path}"));
        }
        text
    }
    let total = report.entries().count().div_ceil(PAGE_SIZE).max(1);
    let current = Rc::new(Cell::new(0usize));
    let text = ui.signal(page_text(report, 0, total));
    let buttons = [
        (
            "previous",
            pert_ui::Icon::ChevronLeft,
            "Previous page",
            false,
        ),
        ("next", pert_ui::Icon::ChevronRight, "Next page", true),
    ]
    .map(|(key, icon, label, next)| {
        let owner = owner.clone();
        let current = current.clone();
        let text = text.clone();
        let help = format!("Show the {} of the report", label.to_lowercase());
        toolbar::action(key, icon, label, help, true, move |_| {
            let page = if next {
                (current.get() + 1).min(total - 1)
            } else {
                current.get().saturating_sub(1)
            };
            if let Some(report) = &owner.borrow().import_report {
                text.set(page_text(report, page, total))?;
                current.set(page);
            }
            Ok(())
        })
    });
    let entries = pert_ui::Container::page(Label::new(text.read_only()).key("entries"));
    Ok(RegionLayout::new()
        .top(
            toolbar::Tools::default()
                .essential(buttons)
                .build(ui, "pages")?,
        )
        .center(entries.key("page"))
        .key("report"))
}
