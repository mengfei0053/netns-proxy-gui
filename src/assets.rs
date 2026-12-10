use gpui_kit::assets::{Assets as DefaultAssets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

icon_assets!(
    ExtraIcons,
    [
        Activity,
        AppWindow,
        ArrowRightLeft,
        Box,
        Cable,
        Layers,
        Lock,
        Pencil,
        Power,
        Radio,
        Route,
        Server,
        Shield,
        ShieldAlert,
        ShieldCheck,
        SlidersHorizontal,
        Terminal,
        Trash,
        Wrench,
    ]
);

/// Combines GPUI Kit's default component icon bundle with the extra Lucide icons
/// used by the network namespace workbench while keeping the binary lean.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        if let Ok(Some(bytes)) = ExtraIcons.load(path) {
            return Ok(Some(bytes));
        }
        DefaultAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = DefaultAssets.list(path)?;
        for extra in ExtraIcons.list(path)? {
            if !items.contains(&extra) {
                items.push(extra);
            }
        }
        Ok(items)
    }
}
