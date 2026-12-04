// 测试夹具：emit_to/emit_to_ui 的第一参是 window label，事件名在第二参；
// 普通 emit 的事件名在第一参。
fn emit_events(app: &AppHandle) {
    let _ = app.emit_to("main-window", "event-alpha", payload);
    let _ = app.emit_to_ui("ui-window", "event-beta", payload);
    let _ = app.emit("event-gamma", payload);
}
