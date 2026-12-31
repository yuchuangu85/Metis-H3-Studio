#!/usr/bin/env python3
"""Intentional violations: hard gates and the limits of the lexical checks."""
import tempfile
from pathlib import Path
import unittest

import quality


class Quality(unittest.TestCase):
    def scan(self, files, baseline=None):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, source in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(source)
            return quality.scan(root, baseline or {})

    def test_file_thresholds_and_growth(self):
        report = self.scan({'src/ui.rs': '//\n' * 800, 'tests/a.rs': '\n' * 701,
                            'src/queue/tests.rs': '\n' * 699, 'engine/a.rs': '\n' * 801})
        self.assertEqual([f['status'] for f in report['findings']].count('warning'), 2)
        self.assertEqual(report['errors'], 1)
        for n, errors in [(510, 0), (511, 1), (501, 0)]:
            report = self.scan({'src/ui.rs': '\n' * n}, {'limits': {'src/ui.rs': {'file_lines': 510}}})
            self.assertEqual(report['errors'], errors)

    def test_function_thresholds(self):
        report = self.scan({'src/f.rs': 'fn huge() {\n' + '\n' * 149 + '}\n' +
                            'fn nested(){' + 'if x {' * 5 + '}' * 6 + '\n' +
                            'fn complex(){' + 'if x {}' * 19 + '}\n' +
                            'fn many(a:T,b:T,c:T,d:T,e:T,f:T,g:T,h:T){}'})
        self.assertEqual({e['metric'] for e in report['findings'] if e['status'] == 'error'},
                         {'function_lines', 'nesting', 'complexity', 'parameters'})

    def test_literals_comments_trait_and_generics(self):
        report = self.scan({'src/f.rs': r'''
            trait Foo { fn decl(&self); }
            fn f<'a, F: Fn(i32,i32)>(a: HashMap<A,B>, b: F, (c,d): (C,D), e: [u8; 4], f: fn(A,B),) {
                /* if x { /* fn bogus(){} */ */ let text = r##"} if if if fs::read(x)"##;
                for x in y { if a && b { match c { 1 => (), _ => () } } }
            }
        '''})
        self.assertEqual(report['functions'], 1)
        self.assertFalse(report['findings'])
        self.assertEqual(report['longest_functions'][0]['complexity'], 5)
        self.assertEqual(report['longest_functions'][0]['parameters'], 5)

    def test_ui_blocking_render_and_view_helpers(self):
        for call in ('fs::read_dir(x)', 'path.is_file()', 'Command::new("x")', 'File::open(x)',
                     'std::thread::sleep(t)', 'f.wait()', 'thread.join()', 'x.lock()', 'serde_json::from_str(x)',
                     'backend::file(path)', 'save_png(buf)', 'image::load_from_memory(b)'):
            with self.subTest(call=call):
                report = self.scan({'src/ui/view/foo.rs': 'fn card(){\n' + call + ';}',
                                    'src/ui/player.rs': 'fn render(){ ' + call + ';}'})
                self.assertEqual(report['errors'], 2)
                self.assertEqual(report['findings'][0]['category'], 'ui')

    def test_ignore_background_test_and_literals_not_ordinary_callbacks(self):
        source = '''fn render() {
            let fake = "fs::read(x)"; // fs::write(x)
            std::thread::spawn(move || { fs::read(x); });
            cx.background_executor().spawn(async move { fs::write(x,y); });
            path.join("name");
        }
        #[cfg(test)] mod tests { fn probe() { fs::write(x,y); } }
        #[test] fn demo() { fs::read(x); }'''
        self.assertEqual(self.scan({'src/ui/view.rs': source})['errors'], 0)
        self.assertEqual(self.scan({'src/ui/view.rs': source + '\nfn event(){ cx.spawn(async {fs::read(x);}); }'})['errors'], 1)

    def test_synchronous_spawn_preparation_is_checked(self):
        for call in ('thread::spawn(make_task(fs::read(x)))',
                     'cx.background_executor().spawn({ let v = fs::read(x); async move { v } })'):
            with self.subTest(call=call):
                report = self.scan({'src/ui/view.rs': 'fn render(){' + call + ';}'})
                self.assertEqual(report['errors'], 1)

    def test_duplicate_builders_with_underscores(self):
        body = ''.join(f'   .property_name_{i}()\n' for i in range(22))
        self.assertEqual(self.scan({'src/a.rs': body, 'src/b.rs': body})['errors'], 1)

    def test_duplicates_span_files_and_honor_literals(self):
        body = ''.join(f'    log("one", value[{i}]);\n' for i in range(18))
        a = 'fn one() {\n' + body + '}\n'
        b = 'fn two() {\n' + body.replace('    ', '  /* ignore */ ') + '}\n'
        report = self.scan({'src/a.rs': a, 'src/b.rs': b})
        self.assertEqual(report['errors'], 1)
        self.assertEqual(report['findings'][0]['category'], 'duplicates')
        self.assertIn('src/a.rs', report['findings'][0]['origin'])
        self.assertEqual(self.scan({'src/a.rs': a, 'src/b.rs': b.replace('one', 'two')})['errors'], 0)
        self.assertEqual(self.scan({'src/a.rs': a + b})['errors'], 1)

    def test_missing_sources_do_not_pass(self):
        with self.assertRaises(ValueError):
            self.scan({})


if __name__ == '__main__':
    unittest.main()
