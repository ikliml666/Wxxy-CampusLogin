// 测试夹具：同一文件含两个 generate_handler! 宏，验证全部遍历而非只取第一个
fn setup() {
    alpha.invoke_handler(tauri::generate_handler![first::one, first::two]);
    beta.invoke_handler(tauri::generate_handler![second::three, second::four]);
}
