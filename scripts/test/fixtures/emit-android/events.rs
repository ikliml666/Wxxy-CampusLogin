// 测试夹具：安卓后端事件发射字面量
fn emit_events(app: &AppHandle) {
    let _ = app.emit("config-changed", payload);
    let _ = app.emit("curfew_event", payload);
}
