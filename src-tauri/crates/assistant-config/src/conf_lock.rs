use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use super::conf_group::ConfGroup;

/// 组级写锁登记表：`GROUP` 短名 → 该组唯一的一把锁。
///
/// 锁本体用 `Box::leak` 提升到 `'static`，保证 `MutexGuard` 可以越过登记表
/// 的互斥区存活。登记表本身只在「查表 / 建锁」的瞬间被持有，不参与写路径的
/// 串行，因此异组取锁不会互相阻塞。
fn registry() -> &'static Mutex<HashMap<&'static str, &'static Mutex<()>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<&'static str, &'static Mutex<()>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 取某配置组的写锁。
///
/// 粒度是「一组一把锁」：同组写路径互斥，异组可并发。获取顺序恒为
/// `CONF_LOCK → lock_group`（命令层先取全局锁再取组锁），不存在反向路径。
pub fn lock_group<C: ConfGroup>() -> MutexGuard<'static, ()> {
    let slot: &'static Mutex<()> = {
        let mut map = registry().lock().unwrap_or_else(|e| e.into_inner());
        map.entry(C::GROUP)
            .or_insert_with(|| Box::leak(Box::new(Mutex::new(()))))
    };
    slot.lock().unwrap_or_else(|e| e.into_inner())
}
