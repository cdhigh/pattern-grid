//! SolidCraft panel + command component. The host provides JSON commands, forms, storage,
//! design notifications, and docked panels through craft:plugin@0.2.0.
wit_bindgen::generate!({ path: "wit/plugin.wit", world: "panel-plugin" });

mod apply;
mod cells;
mod host;
mod ice_ray;
mod math;
mod params;
mod sketch;
mod sketch_refs;
mod store;
mod surface;

use crate::craft::plugin::ui::{
    ButtonSpec, Column, Declarations, DockZone, Layout, Node, PanelSpec, SelectionMode, TableSpec,
    UiEvent, Widget,
};

pub(crate) fn panel_declarations() -> Declarations {
    Declarations {
        ui_version: 1,
        panels: vec![PanelSpec {
            id: store::PANEL_ID.into(),
            title: "Pattern Grid".into(),
            zones: vec![DockZone::Right, DockZone::Bottom],
            layout: Layout {
                root: 0,
                nodes: vec![
                    Node {
                        widget: Widget::Group(vec![1, 2]),
                    },
                    Node {
                        widget: Widget::Toolbar(vec![
                            ButtonSpec {
                                label: "Edit".into(),
                                icon: None,
                                entry: "edit".into(),
                            },
                            ButtonSpec {
                                label: "Rebuild".into(),
                                icon: None,
                                entry: "rebuild".into(),
                            },
                            ButtonSpec {
                                label: "Suppress".into(),
                                icon: None,
                                entry: "suppress".into(),
                            },
                            ButtonSpec {
                                label: "Delete".into(),
                                icon: None,
                                entry: "remove".into(),
                            },
                            ButtonSpec {
                                label: "Close".into(),
                                icon: None,
                                entry: "close".into(),
                            },
                        ]),
                    },
                    Node {
                        widget: Widget::Table(TableSpec {
                            bind: "/patterns".into(),
                            row_id: "id".into(),
                            columns: vec![
                                Column {
                                    key: "name".into(),
                                    label: "Pattern".into(),
                                    unit: None,
                                },
                                Column {
                                    key: "shape".into(),
                                    label: "Shape".into(),
                                    unit: None,
                                },
                                Column {
                                    key: "size".into(),
                                    label: "Size".into(),
                                    unit: None,
                                },
                                Column {
                                    key: "depth".into(),
                                    label: "Depth".into(),
                                    unit: None,
                                },
                                Column {
                                    key: "open_area".into(),
                                    label: "Open %".into(),
                                    unit: None,
                                },
                                Column {
                                    key: "status".into(),
                                    label: "Status".into(),
                                    unit: None,
                                },
                            ],
                            select: SelectionMode::Single,
                            on_select: Some("select".into()),
                            on_edit: Some("edit".into()),
                        }),
                    },
                ],
            },
        }],
        workspaces: vec![],
    }
}

struct Plugin;
impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> host::Result<String> {
        apply::execute(&mut host::SolidCraft, &entry, &params)
    }
}
impl exports::craft::plugin::ui_provider::Guest for Plugin {
    fn describe() -> Declarations {
        panel_declarations()
    }
    fn on_event(_event: UiEvent) -> host::Result<()> {
        // The host invokes entry::execute right after on_event with the same JSON event.
        Ok(())
    }
    fn on_enter(_workspace: String) -> host::Result<()> {
        Ok(())
    }
    fn on_exit(_workspace: String) -> host::Result<()> {
        Ok(())
    }
}
export!(Plugin);
