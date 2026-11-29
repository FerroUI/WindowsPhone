#!/usr/bin/env python3
"""Reject unsafe or incomplete evidence from the real CallLog regression."""
import copy
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
from verify_android_calls import verify

NONCE = 'b' * 32


def observation():
    def receipt(revision, count):
        value = {'revision': revision, 'count': count}
        if count:
            value['acknowledgement'] = {'count': count, 'token': f'00000000-0000-0000-0000-{revision:012d}'}
        return {'kind': 'device', 'response': {'kind': 'missedCalls', 'value': value}}
    before = [{'id': index, 'timestamp': 1000 + index, 'type': 3, 'new': 1, 'is_read': int(index == 2)} for index in (1, 2, 3)]
    after = copy.deepcopy(before)
    for row in after[:2]:
        row['new'] = 0
    proof = {
        'schema': 1, 'nonce': NONCE, 'kind': 'real_calllog_provider_fixture', 'result': 'passed', 'phase': 'complete', 'rf_requests': 0,
        'started_at': 1000, 'completed_at': 2000,
        'guards': {**{key: True for key in ('debug', 'emulator', 'foreground', 'dialer', 'writable', 'nonce_marker')},
                   'hardware': 'ranchu', 'product': 'sdk_gphone64_x86_64', 'abis': ['x86_64']},
        'inserted_rows': [{'id': row['id'], 'timestamp': row['timestamp'], 'number': f"555014{row['id']}", 'is_read': row['is_read']} for row in before],
        'history_limit': 1, 'history_receipt': {'kind': 'device', 'response': {'kind': 'callHistory', 'value': [{'id': 'call-log:2'}]}},
        'rows_initial': [], 'rows_before_ack': before, 'rows_after_ack': after, 'rows_after_repeat': copy.deepcopy(after),
        'rows_after_cleanup': [], 'repeat_receipt': {'kind': 'error', 'message': 'Selection expired'},
        'cleanup': {'deleted_ids': [1, 2, 3], 'remaining_ids': [], 'errors': []},
    }
    for revision, (name, count) in enumerate((('initial', 0), ('captured', 2), ('before_ack', 3), ('after_ack', 1), ('after_repeat', 1), ('cleanup', 0)), 1):
        proof[f'{name}_receipt'] = receipt(revision, count)
    return proof


class CallLogEvidenceTests(unittest.TestCase):
    def marker_publication(self, existing, failure=''):
        script = pathlib.Path(__file__).with_name('smoke-android-calls.sh')
        publication, boundary, _ = script.read_text().partition('\nphone_call_fixture_passed=0\n')
        self.assertTrue(boundary, 'exercise the real harness through marker publication')
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            device = root / 'device'
            marker = device / 'files/windows-phone/phone-call-fixture.enabled'
            marker.parent.mkdir(parents=True)
            if existing is not None:
                marker.write_text(existing)
            prefix = root / 'publish.sh'
            prefix.write_text(publication + '\n')
            driver = root / 'transport.py'
            driver.write_text('''import json, os, pathlib, shlex, subprocess, sys
root = pathlib.Path(os.environ['PHONE_TEST_ROOT'])
device = root / 'device'
marker = device / 'files/windows-phone/phone-call-fixture.enabled'
observations = root / 'observations.jsonl'
def observe(phase):
    with observations.open('a') as stream:
        stream.write(json.dumps({'phase': phase, 'visible': marker.read_text() if marker.exists() else None}) + '\\n')
if sys.argv[1] == 'write':
    target = device / 'files' / sys.argv[2]
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text('')
    observe('truncated')
    target.write_text(sys.argv[3][:8])
    observe('partial')
    if os.environ['PHONE_TEST_FAILURE'] == 'write':
        raise SystemExit(71)
    target.write_text(sys.argv[3] + '\\n')
    observe('complete-before-publication')
else:
    command = shlex.split(sys.argv[2])
    assert command[:2] == ['run-as', 'org.ferroui.phone']
    assert command[2] in ('mv', 'rm')
    if command[2] == 'mv' and os.environ['PHONE_TEST_FAILURE'] == 'rename':
        raise SystemExit(72)
    result = subprocess.run(command[2:], cwd=device, check=False)
    if result.returncode:
        raise SystemExit(result.returncode)
    observe(command[2])
''')
            environment = {**os.environ, 'emulator_started': '1', 'FERROUI_EMU_REUSE': '0',
                           'FERROUI_AVD': 'phone_ui_contract', 'phone_device_nonce': NONCE,
                           'phone_package': 'org.ferroui.phone', 'phone_out': str(root),
                           'PHONE_TEST_ROOT': str(root), 'PHONE_TEST_FAILURE': failure,
                           'PHONE_TEST_PYTHON': sys.executable, 'PHONE_TEST_DRIVER': str(driver),
                           'PHONE_TEST_PREFIX': str(prefix)}
            result = subprocess.run(['bash', '-c', '''
verify_private_avd() { :; }
phase() { :; }
emu_write_file() { "$PHONE_TEST_PYTHON" "$PHONE_TEST_DRIVER" write "$2" "$3"; }
adb_shell() { "$PHONE_TEST_PYTHON" "$PHONE_TEST_DRIVER" shell "$1"; }
source "$PHONE_TEST_PREFIX"
'''], env=environment, capture_output=True, text=True, timeout=5)
            observed = [json.loads(line) for line in (root / 'observations.jsonl').read_text().splitlines()]
            pending = list(marker.parent.glob('*.pending'))
            final = marker.read_text() if marker.exists() else None
            return result, observed, pending, final

    def test_marker_publication_never_exposes_truncated_or_partial_nonce(self):
        for existing in (None, 'a' * 32 + '\n'):
            with self.subTest(existing=existing):
                result, observed, pending, final = self.marker_publication(existing)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(observed, [
                    {'phase': phase, 'visible': existing}
                    for phase in ('truncated', 'partial', 'complete-before-publication')
                ] + [{'phase': 'mv', 'visible': NONCE + '\n'}])
                self.assertFalse(pending)
                self.assertEqual(final, NONCE + '\n')

    def test_failed_marker_write_or_rename_preserves_final_and_removes_only_staging(self):
        for failure, status in (('write', 71), ('rename', 72)):
            for existing in (None, 'a' * 32 + '\n'):
                with self.subTest(failure=failure, existing=existing):
                    result, observed, pending, final = self.marker_publication(existing, failure)
                    self.assertEqual(result.returncode, status, result.stderr)
                    self.assertTrue(all(item['visible'] == existing for item in observed), observed)
                    self.assertFalse(pending)
                    self.assertEqual(final, existing)

    def test_real_shell_guard_refuses_existing_or_unowned_emulators_before_device_actions(self):
        script = pathlib.Path(__file__).with_name('smoke-android-calls.sh')
        for changes in ({'emulator_started': '0'}, {'FERROUI_EMU_REUSE': '1'}, {'FERROUI_AVD': 'personal_avd'}):
            environment = {**os.environ, 'emulator_started': '1', 'FERROUI_EMU_REUSE': '0',
                           'FERROUI_AVD': 'phone_ui_contract', 'phone_device_nonce': NONCE, **changes}
            result = subprocess.run(['bash', str(script)], env=environment, capture_output=True, text=True, timeout=5)
            with self.subTest(changes=changes):
                self.assertEqual(result.returncode, 1)
                self.assertNotIn('CallLog', result.stdout)

    def test_accepts_only_the_complete_native_count_flag_receipt_and_cleanup_proof(self):
        self.assertIn('3→1', verify(observation(), NONCE))

    def test_requires_every_native_guard_and_the_current_nonce(self):
        for guard in ('debug', 'emulator', 'foreground', 'dialer', 'writable', 'nonce_marker'):
            value = observation()
            value['guards'][guard] = False
            with self.subTest(guard=guard), self.assertRaises(ValueError): verify(value, NONCE)
        with self.assertRaises(ValueError): verify(observation(), 'a' * 32)

    def test_rejects_preexisting_calls_and_history_page_counts_used_as_global_counts(self):
        for name, wrong in (('initial', 1), ('captured', 1), ('before_ack', 2), ('after_ack', 0)):
            value = observation()
            value[f'{name}_receipt']['response']['value']['count'] = wrong
            with self.subTest(name=name), self.assertRaises(ValueError): verify(value, NONCE)
        value = observation(); value['history_receipt']['response']['value'].append({'id': 'call-log:1'})
        with self.assertRaises(ValueError): verify(value, NONCE)

    def test_rejects_later_call_acknowledgment_and_any_is_read_change(self):
        for index, field, wrong in ((2, 'new', 0), (0, 'is_read', 1), (1, 'is_read', 0), (0, 'timestamp', 999)):
            value = observation(); value['rows_after_ack'][index][field] = wrong
            value['rows_after_repeat'] = copy.deepcopy(value['rows_after_ack'])
            with self.subTest(index=index, field=field), self.assertRaises(ValueError): verify(value, NONCE)

    def test_rejects_repeat_acceptance_stale_receipts_and_unowned_rows(self):
        value = observation(); value['repeat_receipt'] = value['after_ack_receipt']
        with self.assertRaises(ValueError): verify(value, NONCE)
        value = observation(); value['after_ack_receipt']['response']['value']['revision'] = 1
        with self.assertRaises(ValueError): verify(value, NONCE)
        value = observation(); value['rows_before_ack'].append({'id': 99, 'timestamp': 1005, 'type': 3, 'new': 1, 'is_read': 0})
        with self.assertRaises(ValueError): verify(value, NONCE)

    def test_null_unrelated_read_flags_are_preserved_distinctly_from_zero(self):
        value = observation()
        row = {'id': 9, 'timestamp': 900, 'type': 1, 'new': 0, 'is_read': None}
        for name in ('rows_initial', 'rows_before_ack', 'rows_after_ack', 'rows_after_repeat', 'rows_after_cleanup'):
            value[name].append(copy.deepcopy(row))
        verify(value, NONCE)
        value['rows_after_ack'][-1]['is_read'] = 0
        value['rows_after_repeat'] = copy.deepcopy(value['rows_after_ack'])
        with self.assertRaisesRegex(ValueError, 'IS_READ'): verify(value, NONCE)

    def test_rejects_cleanup_failure_or_extra_deletion_and_rf_actions(self):
        for changes in ({'remaining_ids': [3]}, {'deleted_ids': [1, 2]}, {'deleted_ids': [1, 2, 3, 99]}, {'errors': ['write denied']}):
            value = observation(); value['cleanup'].update(changes)
            with self.subTest(changes=changes), self.assertRaises(ValueError): verify(value, NONCE)
        value = observation(); value['rf_requests'] = 1
        with self.assertRaises(ValueError): verify(value, NONCE)


if __name__ == '__main__':
    unittest.main()
