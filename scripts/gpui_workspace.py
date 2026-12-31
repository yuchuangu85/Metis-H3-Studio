"""Shared TestWindow scratch graph and libtest evidence for Studio runners."""
import re
import shutil

BIN = 'metis-h3-studio'
GPUI_TESTS = [
    'ui::state::acceptance::studio_roundtrip',
    'ui::state::acceptance::refresh::live_panels_leave_unrelated_views_alone',
    'ui::state::acceptance::brush::immediate_consumers_and_close_follow_the_right_stroke',
]


def prepare_workspace(root, work):
    # Keep this copy alive through execution: fixtures use CARGO_MANIFEST_DIR.
    # Resolve test-support without copying or changing the product Cargo.lock.
    manifest = (root / 'Cargo.toml').read_text(encoding='utf-8')
    pin = re.search(r'^gpui-kit\s*=\s*"(=[^"]+)"', manifest, re.M)
    if not pin:
        raise ValueError('expected an exact gpui-kit pin in Cargo.toml')
    shutil.copytree(root / 'src', work / 'src')
    shutil.copy2(root / 'build.rs', work)
    (work / 'Cargo.toml').write_text(
        manifest + '\n[dev-dependencies]\n'
        f'gpui-kit = {{ version = "{pin[1]}", features = ["test-support"] }}\n', encoding='utf-8')
    for name in ('native', 'assets', 'tests', 'packaging'):
        (work / name).symlink_to(root / name, target_is_directory=True)
    cases = work / 'src/ui/state/acceptance'
    shutil.copytree(root / 'tests/gpui', cases)
    (cases / 'workspace.rs').rename(cases / 'mod.rs')
    with (work / 'src/ui/state.rs').open('a', encoding='utf-8') as state:
        print('\n#[cfg(test)] mod acceptance;', file=state)


def check_tests(text, expected):
    passed = re.findall(r'^test result: ok\. (\d+) passed; 0 failed; 0 ignored;', text, re.M)
    if passed != [str(expected)] or not expected:
        raise RuntimeError(f'expected {expected} exact tests: {text[-2000:]}')
    return int(passed[0])


def frame_metrics(text):
    frames = {}
    for page, median, p95 in re.findall(r'ui-frame (\w+) n=50 median_us=(\d+) p95_us=(\d+)$', text, re.M):
        if page in frames or not 0 < int(median) <= int(p95):
            raise ValueError(f'duplicate or invalid frame timing: {page}')
        frames[page] = dict(n=50, median_us=int(median), p95_us=int(p95))
    if set(frames) != {'Create', 'Jobs', 'Library'}:
        raise ValueError('expected GPUI frame measurements for Create, Jobs and Library')
    return frames
