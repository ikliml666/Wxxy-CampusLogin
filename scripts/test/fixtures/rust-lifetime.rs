// 测试夹具：Rust &'static 生命周期不能当字符串字面量；
// 注释里的 phantom emit 必须被剥离，真实 emit 仍提取。
fn f(a: &'static str, b: &str, c: char) {
    // app.emit("phantom-lifetime", payload);
    // app.emit('phantom-single', payload);
    let _ = app.emit("real-event", payload)
    let ch = 'a'
    let nl = '\n'
}
