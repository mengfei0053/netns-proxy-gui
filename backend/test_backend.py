import argparse
import importlib.machinery
import importlib.util
import json
import socket
import tempfile
import threading
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

HERE = Path(__file__).resolve().parent


def load_module(name, file):
    loader = importlib.machinery.SourceFileLoader(name, str(HERE / file))
    spec = importlib.util.spec_from_loader(name, loader)
    if spec is None:
        raise ImportError(f'could not load {file}')
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


helper = load_module('helper', 'netns-proxy')
dns = load_module('dns', 'dns-relay.py')
installer = load_module('installer', 'install-embedded.py')
probe_service = load_module('probe_service', 'probe-service.py')
command_capture = load_module('command_capture', 'capture.py')
try:
    desktop = load_module('desktop_apps', 'desktop-apps.py')
except ImportError:
    desktop = None
QUERY = bytes.fromhex(' abcd 0100 0001 0000 0000 0000 076578616d706c6503636f6d00 0001 0001 ')


class NetworkTests(unittest.TestCase):
    def test_name_and_port(self):
        self.assertEqual(helper.config_name('grok-test'), 'grok-test')
        self.assertEqual(helper.port_number('20112'), 20112)
        self.assertEqual(helper.ipv4_host('127.0.0.1'), '127.0.0.1')
        self.assertEqual(helper.ipv4_host('192.168.1.20'), '192.168.1.20')
        for name in ('', 'x/y', 'x;id', '-flag', 'A', 'a' * 25):
            with self.assertRaises(argparse.ArgumentTypeError):
                helper.config_name(name)
        with self.assertRaises(argparse.ArgumentTypeError):
            helper.port_number('65536')
        for bad_host in ('', '0.0.0.0', '224.0.0.1', '255.255.255.255', 'localhost', '127.0.0.1,fork'):
            with self.assertRaises(argparse.ArgumentTypeError):
                helper.ipv4_host(bad_host)

    def test_slot_selection_skips_active_and_overlapping_subnets(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'npg-old.json').write_text(json.dumps({'slot': 1}))
            response = helper.subprocess.CompletedProcess([], 0, '[{"dst":"10.207.252.0/30"}]', '')
            with patch.object(helper, 'STATE', root), patch.object(helper, 'run', return_value=response):
                net = helper.find_slot('test')
            self.assertEqual(net.slot, 2)
            self.assertEqual((net.host, net.peer), ('10.207.252.9', '10.207.252.10'))

    def test_status_distinguishes_unverified_tun_from_missing_tun(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(helper, 'STATE', Path(folder)):
            net = helper.Network('test', 0)
            helper.write_state(net, 20112, ready=True)
            with (patch.object(helper, 'namespace_exists', return_value=True) as namespace,
                  patch.object(helper, 'unit_active', return_value=True) as service,
                  patch.object(helper, 'matching_units', return_value=['npg-test-app.service']) as apps,
                  patch.object(helper, 'run') as command,
                  patch.object(helper.os, 'geteuid', return_value=1000) as uid):
                report = helper.status('test')
                self.assertEqual((report['state'], report['tun']), ('running', None))
                self.assertTrue(report['app_running'])
                self.assertEqual(report['app_instances'], 1)
                command.assert_not_called()

                apps.return_value = []
                report = helper.status('test')
                self.assertFalse(report['app_running'])
                self.assertEqual(report['app_instances'], 0)

                service.return_value = False
                self.assertEqual(helper.status('test')['state'], 'degraded')
                service.return_value = True
                namespace.return_value = False
                self.assertEqual(helper.status('test')['state'], 'degraded')

                namespace.return_value = True
                uid.return_value = 0
                command.return_value.returncode = 1
                report = helper.status('test')
                self.assertEqual((report['state'], report['tun']), ('degraded', False))
                command.return_value.returncode = 0
                report = helper.status('test')
                self.assertEqual((report['state'], report['tun']), ('running', True))

    def test_matching_units_isolates_similar_profile_names(self):
        net = helper.Network('grok', 0)
        stdout = '\n'.join([
            'npg-grok-app.service loaded active running app',
            'npg-grok-app-1.service loaded active running term1',
            'npg-grok-app-12.service loaded active running term12',
            'npg-grok-grok.service loaded active running legacy',
            'npg-grok-app-1-relay.service loaded active running unrelated profile',
            'npg-grok-app-other.service loaded active running unrelated',
        ])
        response = helper.subprocess.CompletedProcess([], 0, stdout, '')
        with patch.object(helper, 'run', return_value=response):
            units = helper.matching_units(net, 'app', active_only=True)
        self.assertEqual(units, [
            'npg-grok-app.service',
            'npg-grok-app-1.service',
            'npg-grok-app-12.service',
            'npg-grok-grok.service',
        ])

    def test_probe_uses_local_socket_without_entering_namespace(self):
        info = {'state': 'running', 'slot': 0}
        response = {'public_ip': '8.8.8.8', 'country': 'US', 'region': 'California', 'city': 'Test',
                    'metrics': {'latency_ms': 125, 'download_bytes_per_second': 500000}}
        with (tempfile.TemporaryDirectory(dir='/tmp') as folder, socket.socket(socket.AF_UNIX) as server,
              patch.object(helper, 'STATE', Path(folder)), patch.object(helper, 'status', return_value=info),
              patch.object(helper.Network, 'inside') as inside):
            server.bind(str(helper.Network('test', 0).probe_socket))
            server.listen(1)
            def respond():
                conn, _ = server.accept()
                with conn:
                    conn.sendall(json.dumps(response).encode() + b'\n')
            worker = threading.Thread(target=respond, daemon=True)
            worker.start()
            self.assertEqual(helper.probe('test'), {**info, **response})
            worker.join(1)
            inside.assert_not_called()
            with self.assertRaisesRegex(RuntimeError, '重新启动'):
                helper.probe('old')

    def test_app_launch_preserves_allowlisted_session_settings(self):
        args = argparse.Namespace(current_desktop='ubuntu:GNOME', desktop_session='ubuntu',
                                  config_home='/home/alice/Custom settings/$literal',
                                  keyring_control='/run/user/1000/keyring', state_home='x' * 4097,
                                  https_proxy='http://excluded', dbus_session_bus_address='excluded')
        account = SimpleNamespace(pw_uid=1000, pw_dir='/home/alice', pw_name='alice')
        env = dict(item.split('=', 1) for item in helper.app_environment(args, account))
        self.assertEqual(env['XDG_CURRENT_DESKTOP'], 'ubuntu:GNOME')
        self.assertEqual(env['DESKTOP_SESSION'], 'ubuntu')
        self.assertEqual(env['XDG_CONFIG_HOME'], '/home/alice/Custom settings/$literal')
        self.assertEqual(env['GNOME_KEYRING_CONTROL'], '/run/user/1000/keyring')
        self.assertEqual(env['DBUS_SESSION_BUS_ADDRESS'], 'unix:path=/run/user/1000/bus')
        self.assertNotIn('HTTPS_PROXY', env)
        self.assertNotIn('XDG_STATE_HOME', env)
        with patch.object(helper, 'run') as command:
            helper.launch_service(helper.Network('test', 0), 'grok', '/usr/bin/env', 'X=$literal')
        self.assertIn('--expand-environment=no', command.call_args.args)
        self.assertEqual(command.call_args.args[-1], 'X=$literal')

    def test_app_argv_rejects_invalid_arguments(self):
        data = ['/usr/bin/demo', 'value with spaces', '$literal', '--flag']
        self.assertEqual(helper.app_argv(json.dumps(data)), data)
        for invalid in ([], ['relative'], ['/usr/bin/demo', 7], ['/bin/demo', '\0']):
            with self.assertRaises(ValueError):
                helper.app_argv(json.dumps(invalid))

    def test_launch_app_places_argv_after_privilege_drop(self):
        account = SimpleNamespace(pw_uid=1000, pw_gid=1000, pw_dir='/home/alice', pw_name='alice')
        args = argparse.Namespace(name='test', display=':0', wayland_display='',
                                  app_argv=json.dumps(['/usr/bin/editor', 'a b', '$HOME']),
                                  allow_multiple=False)
        with (patch.dict(helper.os.environ, {'PKEXEC_UID': '1000'}),
              patch.object(helper.pwd, 'getpwuid', return_value=account),
              patch.object(helper, 'status', return_value={'state': 'running', 'slot': 0}),
              patch.object(helper, 'matching_units', return_value=[]),
              patch.object(helper, 'unit_active', return_value=True),
              patch.object(helper.time, 'sleep'),
              patch.object(helper, 'launch_service') as command):
            helper.launch_app(args)
        argv = command.call_args.args
        self.assertEqual(argv[1], 'app')
        self.assertIn('--reuid=1000', argv)
        self.assertIn('--no-new-privs', argv)
        self.assertLess(argv.index('/usr/bin/setpriv'), argv.index('/usr/bin/env'))
        self.assertEqual(argv[-3:], ('/usr/bin/editor', 'a b', '$HOME'))

    def test_launch_app_single_and_multi_instance_behavior(self):
        account = SimpleNamespace(pw_uid=1000, pw_gid=1000, pw_dir='/home/alice', pw_name='alice')
        single_args = argparse.Namespace(name='grok', display=':0', wayland_display='',
                                         app_argv=json.dumps(['/usr/bin/grok-bot']),
                                         allow_multiple=False)
        with (patch.dict(helper.os.environ, {'PKEXEC_UID': '1000'}),
              patch.object(helper.pwd, 'getpwuid', return_value=account),
              patch.object(helper, 'status', return_value={'state': 'running', 'slot': 0}),
              patch.object(helper, 'matching_units', return_value=['npg-grok-app.service'])):
            with self.assertRaisesRegex(RuntimeError, 'already running'):
                helper.launch_app(single_args)

        multi_args = argparse.Namespace(name='cli', display=':0', wayland_display='',
                                        app_argv=json.dumps(['/usr/bin/bash']),
                                        allow_multiple=True)
        with (patch.dict(helper.os.environ, {'PKEXEC_UID': '1000'}),
              patch.object(helper.pwd, 'getpwuid', return_value=account),
              patch.object(helper, 'status', return_value={'state': 'running', 'slot': 0}),
              patch.object(helper, 'unit_exists', side_effect=[True, False]),
              patch.object(helper, 'unit_active', return_value=True),
              patch.object(helper.time, 'sleep'),
              patch.object(helper, 'launch_service') as command):
            helper.launch_app(multi_args)
        self.assertEqual(command.call_args.args[1], 'app-2')

    def test_stop_app_stops_only_app_instances(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(helper, 'STATE', Path(folder)):
            net = helper.Network('cli', 0)
            helper.write_state(net, 20112, ready=True)
            with (patch.object(helper, 'matching_units', return_value=['npg-cli-app-1.service', 'npg-cli-app-2.service']),
                  patch.object(helper, 'unit_exists', side_effect=lambda u: u.startswith('npg-cli-app-')),
                  patch.object(helper, 'run') as command):
                helper.stop_app('cli')
            stopped = [call.args[2] for call in command.call_args_list]
            self.assertEqual(stopped, ['npg-cli-app-1.service', 'npg-cli-app-2.service'])

    def test_no_fallback_exit(self):
        net = helper.Network('test', 0)
        rules = helper.rules(net)
        self.assertIn('oifname "uplink" meta skuid 0 ip daddr 10.207.252.1 tcp dport 19651 accept', rules)
        self.assertIn('oifname "tun0" meta nfproto ipv4 meta l4proto tcp accept', rules)
        self.assertEqual(rules.count('policy drop'), 3)

    def test_socks5_greeting(self):
        with socket.socket() as server:
            server.bind(('127.0.0.1', 0))
            server.listen(1)
            def respond():
                conn, _ = server.accept()
                with conn, conn.makefile('rb') as reader:
                    if reader.read(3) == b'\x05\x01\x00':
                        conn.sendall(b'\x05\x00')
            worker = threading.Thread(target=respond, daemon=True)
            worker.start()
            helper.check_socks(server.getsockname()[1])
            worker.join(1)
            self.assertFalse(worker.is_alive())


class CommandCaptureTests(unittest.TestCase):
    def test_captures_both_streams_and_nonzero_exit(self):
        result = command_capture.capture(['/usr/bin/python3', '-c',
            "import sys; print('out'); print('err', file=sys.stderr); sys.exit(7)"], {})
        self.assertEqual(result, {'exit_code': 7, 'stdout': 'out\n', 'stderr': 'err\n', 'truncated': False})

    def test_bounds_output_while_draining_pipes(self):
        result = command_capture.capture(['/usr/bin/python3', '-c', "print('x' * 100000)"], {})
        self.assertEqual(result['exit_code'], 0)
        self.assertEqual(len(result['stdout']), command_capture.OUTPUT_LIMIT)
        self.assertTrue(result['truncated'])


class ProbeServiceTests(unittest.TestCase):
    def test_geo_response_and_fallback(self):
        geo = {'ip': '8.8.8.8', 'country': 'US', 'region': 'CA', 'city': 'Test', 'unrelated': 'discard'}
        with patch.object(probe_service, 'get', return_value=json.dumps(geo)) as request:
            result = probe_service.lookup()
            self.assertEqual(result, {'public_ip': '8.8.8.8', 'country': 'US', 'region': 'CA', 'city': 'Test'})
            request.assert_called_once_with(probe_service.GEO_URL, 6)
        with patch.object(probe_service, 'get', side_effect=[OSError('offline'), '8.8.8.8\n']):
            self.assertEqual(probe_service.lookup(), {'public_ip': '8.8.8.8'})
        for value in ('', '<html>', '::1', '10.0.0.1', '224.0.0.1'):
            with self.assertRaises(ValueError):
                probe_service.public_ipv4(value)


    def test_download_metrics_and_timeout(self):
        for returncode, output, expected in (
            (0, '200 0.1254 2097152 500000', {'latency_ms': 125, 'download_bytes_per_second': 500000}),
            (28, '200 1.500 65536 6553', {'latency_ms': 1500, 'download_bytes_per_second': 6553}),
            (28, '200 1.500 1024 102', {'latency_ms': 1500}),
            (0, '200 0.250 1024 4096', {'latency_ms': 250}),
            (0, '200 0.250 2097152 inf', {'latency_ms': 250}),
            (22, '403 0.125 0 0', {}),
            (28, '000 0 0 0', {}),
            (0, '200 NaN 2097152 500000', {}),
            (0, 'invalid stats', {}),
        ):
            with self.subTest(output=output), patch.object(probe_service.subprocess, 'run') as run:
                run.return_value = probe_service.subprocess.CompletedProcess([], returncode, output)
                self.assertEqual(probe_service.measure_download(), expected)
                argv = run.call_args.args[0]
                self.assertIn('--noproxy', argv)
                self.assertEqual(argv[argv.index('--output') + 1], '/dev/null')
                self.assertEqual(argv[argv.index('--max-filesize') + 1], str(probe_service.DOWNLOAD_BYTES))
                self.assertEqual(argv[-1], probe_service.DOWNLOAD_URL)

    def test_connection_keeps_independent_results(self):
        ip = {'public_ip': '8.8.8.8'}
        error = {'error': 'IP unavailable'}
        metrics = {'latency_ms': 125}
        for lookup, download, expected in (
            (ip, metrics, {**ip, 'metrics': metrics}),
            (ip, {}, {**ip, 'metrics': {}}),
            (error, metrics, {'metrics': metrics}),
            (error, {}, {'error': 'Connection test failed. Check the proxy, DNS, and test endpoints.'}),
        ):
            with (self.subTest(lookup=lookup, download=download),
                  patch.object(probe_service, 'lookup', return_value=lookup),
                  patch.object(probe_service, 'measure_download', return_value=download)):
                self.assertEqual(probe_service.probe_connection(), expected)


class DesktopTests(unittest.TestCase):
    def test_desktop_argument_expansion_is_not_shell_execution(self):
        if desktop is None:
            self.skipTest('requires python3-gi')
            return
        with patch('shutil.which', return_value='/usr/bin/example'):
            argv = desktop.desktop_argv('example "a b" %c %i %% %k %U', 'My App', '/a b.desktop', 'icon')
            self.assertEqual(argv, ['/usr/bin/example', 'a b', 'My App', '--icon', 'icon', '%', '/a b.desktop'])
            with self.assertRaises(ValueError):
                desktop.desktop_argv('example %X', 'a', '/a.desktop', None)


class DnsTests(unittest.TestCase):
    def test_servfail_preserves_id_and_question(self):
        with patch.object(dns.socket, 'create_connection', side_effect=OSError('offline')):
            reply = dns.lookup(QUERY)
        self.assertEqual(reply[:4], bytes.fromhex('abcd8182'))
        self.assertEqual(reply[12:], QUERY[12:])

    def test_rejects_malformed_questions_and_accepts_valid_truncation(self):
        self.assertIsNone(dns.short_response(QUERY[:15], 0x8280))
        self.assertIsNone(dns.lookup(b''))
        self.assertEqual(dns.short_response(QUERY, 0x8280)[:4], bytes.fromhex('abcd8380'))


class InstallerTests(unittest.TestCase):
    def test_replaces_old_content_and_preserves_identical_files(self):
        sources = {'dns-relay.py': 'new DNS\n', 'probe-service.py': 'new probe\n', 'capture.py': 'new capture\n', 'netns-proxy': 'new helper\n'}
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / 'backend'
            target.mkdir()
            for name, mode in installer.FILES.items():
                (target / name).write_text('old\n')
                (target / name).chmod(mode)
            # Unit-test file updates without requiring root; lstat still rejects symlinks.
            with patch.object(installer, 'protected', side_effect=self.check_test_path):
                installer.install(target, sources)
                first = {name: (target / name).stat().st_ino for name in sources}
                installer.install(target, sources)
            self.assertEqual(first, {name: (target / name).stat().st_ino for name in sources})
            for name, content in sources.items():
                self.assertEqual((target / name).read_text(), content)

    def test_refuses_symlink_without_updating_other_file(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / 'backend'
            target.mkdir()
            (target / 'dns-relay.py').write_text('old\n')
            (target / 'netns-proxy').symlink_to('/dev/null')
            with (patch.object(installer, 'protected', side_effect=self.check_test_path),
                  self.assertRaises(RuntimeError)):
                installer.install(target, {'dns-relay.py': 'new', 'probe-service.py': 'probe', 'capture.py': 'capture', 'netns-proxy': 'new'})
            self.assertEqual((target / 'dns-relay.py').read_text(), 'old\n')

    @staticmethod
    def check_test_path(path, kind):
        info = path.lstat()
        if not kind(info.st_mode):
            raise RuntimeError('invalid file type')
        return info


if __name__ == '__main__':
    unittest.main()
