"""Discover and resolve desktop entries as the unprivileged GUI user."""
import json
import os
import re
import shutil
import sys
from pathlib import Path

from gi.repository import Gio, GLib  # pyright: ignore[reportAttributeAccessIssue]

FIELD = re.compile(r'%(.)|%$')
CHROMIUM = {'chromium', 'chromium-browser', 'chrome', 'google-chrome', 'google-chrome-stable',
            'brave', 'brave-browser', 'microsoft-edge', 'vivaldi', 'electron'}


def desktop_argv(command, name, filename, icon):
    _, parts = GLib.shell_parse_argv(command)
    argv = []
    replacements = {'%': '%', 'c': name, 'k': filename}

    def expand(match):
        code = match.group(1)
        if code not in replacements:
            raise ValueError(f'unsupported desktop field code: {match.group(0)}')
        return replacements[code]

    for part in parts:
        if part in ('%f', '%F', '%u', '%U'):
            continue  # The button opens the app without a file or URL.
        if part == '%i':
            if icon:
                argv.extend(('--icon', icon))
            continue
        argv.append(FIELD.sub(expand, part))
    if not argv or not argv[0]:
        raise ValueError('desktop entry has no executable')
    exe = shutil.which(argv[0])
    if not exe or not os.path.isabs(exe):
        raise ValueError('desktop executable was not found')
    argv[0] = exe
    return argv


def native_entry(info):
    if (not info or not info.should_show() or info.get_boolean('DBusActivatable') or
            info.get_boolean('Terminal') or info.get_string('X-Flatpak') or
            info.get_string('X-SnapInstanceName')):
        return False
    exe = Path(info.get_executable() or '')
    return exe.name not in ('flatpak', 'snap', 'gtk-launch', 'gio') and not str(exe).startswith('/snap/')


def preferred_entry(app):
    # Use the vendor desktop command when present; a user override can force a
    # 127.0.0.1 proxy in the host namespace, which is not reachable here.
    app_id = app.get_id() or ''
    for root in GLib.get_system_data_dirs():
        if '/' in app_id or not app_id.endswith('.desktop'):
            break
        filename = Path(root) / 'applications' / app_id
        if filename.is_file():
            entry = Gio.DesktopAppInfo.new_from_filename(str(filename))
            if native_entry(entry):
                return entry
    return app


def catalog():
    return sorted(({'id': info.get_id(), 'name': info.get_display_name()}
                   for info in Gio.AppInfo.get_all() if info.get_id() and native_entry(info)),
                  key=lambda item: (item['name'].casefold(), item['id']))


def launch_argv(app_id):
    app = Gio.DesktopAppInfo.new(app_id)
    if not native_entry(app):
        raise ValueError('desktop entry is missing or cannot be launched inside a network namespace')
    entry = preferred_entry(app)
    argv = desktop_argv(entry.get_commandline(), entry.get_display_name(), entry.get_filename(),
                        entry.get_string('Icon'))
    resolved = Path(argv[0]).resolve()
    if ('--no-proxy-server' not in argv and
            (resolved.name in CHROMIUM or (resolved.parent / 'resources/app.asar').is_file())):
        position = argv.index('--') if '--' in argv else len(argv)
        argv.insert(position, '--no-proxy-server')
    return argv


def main():
    args = sys.argv[1:]
    if args == ['list']:
        payload = catalog()
    elif len(args) == 3 and args[0] == 'command':
        executable, arguments = args[1:]
        try:
            exists = Path(executable).is_file() and os.access(executable, os.X_OK)
        except OSError as error:
            raise ValueError('无法检查命令行程序。') from error
        if not os.path.isabs(executable) or not exists:
            raise ValueError('命令行程序不存在或不可执行。')
        try:
            _, parsed = GLib.shell_parse_argv('command ' + arguments)
        except GLib.Error as error:
            raise ValueError('命令参数的引号或转义格式不正确。') from error
        payload = [executable, *parsed[1:]]
    elif len(args) == 2 and args[0] == 'resolve' and args[1].endswith('.desktop') and '/' not in args[1]:
        payload = launch_argv(args[1])
    else:
        raise ValueError('expected list, resolve DESKTOP_ID, or command EXECUTABLE ARGUMENTS')
    print(json.dumps(payload))


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, GLib.Error) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
