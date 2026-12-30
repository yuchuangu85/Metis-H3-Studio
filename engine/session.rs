//! Serial, task-local DiT and prompt-context cache. It does not start a sampling worker.
use crate::resident::Dit;
use mmh3_core::tensor::Tensor;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    error::Error,
    io::{self, BufRead, Read, Write},
};

type Key = Vec<(String, String)>;
type PromptKey = (String, String, String);
const PROMPT_CACHE_MAX: usize = 16;

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static CACHED: RefCell<Option<(Key, Dit)>> = const { RefCell::new(None) };
    static PROMPTS: RefCell<Vec<(PromptKey, Tensor)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn cached_prompt(path: &str, precision: &str, prompt: &str) -> Option<Tensor> {
    if !ACTIVE.get() {
        return None;
    }
    PROMPTS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let idx = cache
            .iter()
            .position(|((p, prec, text), _)| p == path && prec == precision && text == prompt)?;
        let entry = cache.remove(idx);
        let tensor = entry.1.clone();
        cache.push(entry);
        Some(tensor)
    })
}

pub(crate) fn cache_prompt(path: &str, precision: &str, prompt: &str, context: &Tensor) {
    if !ACTIVE.get() {
        return;
    }
    let key = (path.to_owned(), precision.to_owned(), prompt.to_owned());
    PROMPTS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(idx) = cache.iter().position(|(k, _)| *k == key) {
            cache.remove(idx);
        }
        cache.push((key, context.clone()));
        if cache.len() > PROMPT_CACHE_MAX {
            cache.remove(0);
        }
    });
}

pub(crate) fn take(
    options: &HashMap<&str, &str>,
    file: &str,
) -> Result<(Option<Key>, Dit), Box<dyn Error>> {
    let key = ACTIVE.get().then(|| {
        let mut key = vec![(String::new(), file.to_owned())];
        key.extend(
            options
                .iter()
                .filter(|(k, _)| {
                    !matches!(
                        **k,
                        "out"
                            | "prompt"
                            | "seed"
                            | "width"
                            | "height"
                            | "frames"
                            | "steps"
                            | "draft-steps"
                            | "first-frame"
                            | "last-frame"
                            // Window geometry changes the sampling plan, not the loaded weights.
                            | "metis-joint-window"
                            | "metis-window-prompts"
                            | "metis-overlap"
                            | "metis-tail-in"
                            | "metis-tail-out"
                    )
                })
                .map(|(k, v)| (k.to_string(), v.to_string())),
        );
        key.sort_unstable();
        key
    });
    if let Some((previous, dit)) = CACHED.with(RefCell::take)
        && key.as_ref() == Some(&previous)
    {
        println!("Metis local session: reused DiT");
        return Ok((key, dit));
    }
    Ok((key, crate::metal::load_dit(options, "dit", file)?))
}

pub(crate) fn clear() {
    CACHED.with(|cache| {
        cache.take();
    });
}

pub(crate) fn keep(key: Option<Key>, dit: Dit) {
    // Leave room for decode and the next prompt. Low-memory machines can
    // continue using the same session without retaining weights.
    if let Some(key) = key
        && mmh3_metal::free_bytes().is_ok_and(|free| free >= 16 * (1 << 30))
    {
        CACHED.with(|cache| {
            cache.replace(Some((key, dit)));
        });
    }
}

pub(crate) fn sample<T>(
    mut work: impl FnMut() -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let result = work();
    if ACTIVE.get()
        && result
            .as_ref()
            .is_err_and(|e| crate::resident::out_of_memory(&**e))
    {
        clear();
        println!("Metis local session: retrying sampling without a resident DiT");
        ACTIVE.set(false);
        return work();
    }
    result
}

fn number(input: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

pub fn run(usage: &'static str) -> Result<(), Box<dyn Error>> {
    let mut input = io::stdin().lock();
    println!("METIS_LOCAL_SESSION_V1");
    io::stdout().flush()?;
    while !input.fill_buf()?.is_empty() {
        let argc = number(&mut input)?;
        if argc == 0 {
            break;
        }
        if argc > 256 {
            return Err("too many Metis session arguments".into());
        }
        let mut remaining = 1024_usize * 1024;
        let mut args = Vec::with_capacity(argc as usize);
        for _ in 0..argc {
            let len = number(&mut input)? as usize;
            remaining = remaining
                .checked_sub(len)
                .ok_or("Metis session request is too large")?;
            let mut bytes = vec![0; len];
            input.read_exact(&mut bytes)?;
            args.push(String::from_utf8(bytes)?);
        }
        ACTIVE.set(true);
        crate::generation::starting();
        if let Err(error) = crate::generate::run(&args, usage) {
            clear();
            println!(
                "METIS_LOCAL_ERROR_V1 {}",
                error.to_string().replace(['\r', '\n'], " ")
            );
            io::stdout().flush()?;
            return Err(error);
        }
        println!("METIS_LOCAL_OK_V1");
        io::stdout().flush()?;
    }
    clear();
    PROMPTS.with(|cache| cache.borrow_mut().clear());
    Ok(())
}
