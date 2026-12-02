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
    lock_named(C::GROUP)
}

/// 按静态键取锁，供不属于任何 [`ConfGroup`] 的写路径使用（I27 §13.2）。
///
/// 键必须是 `'static`：登记表按键复用同一把 `Mutex`，动态键需要 `Box::leak`
/// 才能满足生命周期，那会变成无界泄漏。
pub fn lock_named(key: &'static str) -> MutexGuard<'static, ()> {
    let slot: &'static Mutex<()> = {
        let mut map = registry().lock().unwrap_or_else(|e| e.into_inner());
        map.entry(key)
            .or_insert_with(|| Box::leak(Box::new(Mutex::new(()))))
    };
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::lock_named;

    #[test]
    fn lock_named_excludes_same_key() {
        let guard = lock_named("test-lock-named-same");
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let _g = lock_named("test-lock-named-same");
            tx.send(()).unwrap();
        });
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "同键第二次取锁必须等待第一次释放"
        );
        drop(guard);
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        handle.join().unwrap();
    }

    #[test]
    fn lock_named_allows_other_keys() {
        let guard = lock_named("test-lock-named-a");
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let _g = lock_named("test-lock-named-b");
            tx.send(()).unwrap();
        });
        rx.recv_timeout(Duration::from_millis(100))
            .expect("异键取锁不应被阻塞");
        handle.join().unwrap();
        drop(guard);
    }
}
