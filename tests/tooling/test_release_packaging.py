#!/usr/bin/env python3
"""Release gates reject modified payloads and unaccepted notarization responses."""
import hashlib, io, json, os, pathlib, subprocess, sys, tarfile, tempfile, unittest
from unittest.mock import patch
ROOT=pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'build_tools/packaging'))
import notarize_payload, sign_payload, portable_runtime, publish_release

def release_fixture(root):
    (root/'kyna-test.tar.gz').write_bytes(b'archive')
    (root/'SHA256SUMS').write_text(hashlib.sha256(b'archive').hexdigest()+'  kyna-test.tar.gz\n')

class ReleasePackagingTests(unittest.TestCase):

    def test_release_checksum_manifest_rejects_modified_or_uncovered_assets(self):
        cases={
            'modified':('0'*64+'  kyna-test.tar.gz\n','checksum mismatch'),
            'missing':('','missing checksums'),
            'duplicate':((hashlib.sha256(b'archive').hexdigest()+'  kyna-test.tar.gz\n')*2,'Duplicate'),
            'unstaged':(hashlib.sha256(b'archive').hexdigest()+'  absent.zip\n','unstaged'),
            'escape':(hashlib.sha256(b'archive').hexdigest()+'  ../outside.zip\n','Malformed'),
            'malformed':('checksums','Malformed'),
        }
        for name,(manifest,message) in cases.items():
            with self.subTest(name=name),tempfile.TemporaryDirectory() as temporary:
                root=pathlib.Path(temporary);release_fixture(root)
                (root/'SHA256SUMS').write_text(manifest)
                with patch.object(publish_release.subprocess,'run') as run:
                    with self.assertRaisesRegex(RuntimeError,message):
                        publish_release.publish('owner/repo','v1.0.16',root)
                    run.assert_not_called()

    def test_release_rejects_added_payload_without_checksum(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            (root/'unlisted.apk').write_bytes(b'new')
            with patch.object(publish_release.subprocess,'run') as run:
                with self.assertRaisesRegex(RuntimeError,'missing checksums: unlisted.apk'):
                    publish_release.publish('owner/repo','v1.0.16',root)
                run.assert_not_called()

    def test_nested_release_artifacts_are_rejected_before_upload(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            nested=root/'build-android';nested.mkdir();(nested/'smoke.apk').write_bytes(b'apk')
            with patch.object(publish_release.subprocess,'run') as run:
                with self.assertRaisesRegex(RuntimeError,'flat directory'):
                    publish_release.publish('owner/repo','v1.0.16',root)
                run.assert_not_called()

    def test_release_without_checksums_is_rejected_before_upload(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);(root/'smoke.apk').write_bytes(b'apk')
            with patch.object(publish_release.subprocess,'run') as run:
                with self.assertRaisesRegex(RuntimeError,'checksums are missing'):
                    publish_release.publish('owner/repo','v1.0.16',root)
                run.assert_not_called()

    def test_prepared_draft_receives_assets_before_publication(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root);(root/'kyna-test.tar.gz').write_bytes(b'archive')
            view=subprocess.CompletedProcess([],0,stdout='{"isDraft":true}')
            with patch.object(publish_release.subprocess,'run',return_value=view) as run:
                publish_release.publish('owner/repo','v1.0.16',root)
            commands=[call.args[0] for call in run.call_args_list]
            self.assertEqual([command[2] for command in (commands[0],commands[1],commands[3])],['view','upload','edit'])
            self.assertEqual(commands[2],['gh','api','repos/owner/repo/git/ref/tags/v1.0.16'])
            self.assertIn('--draft=false',commands[-1]);self.assertIn('--prerelease=false',commands[-1])

    def test_published_release_is_never_replaced(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            view=subprocess.CompletedProcess([],0,stdout='{"isDraft":false}')
            with patch.object(publish_release.subprocess,'run',return_value=view) as run:
                with self.assertRaisesRegex(RuntimeError,'already published'):
                    publish_release.publish('owner/repo','v1.0.16',root)
                self.assertEqual(run.call_count,1)

    def test_failed_upload_keeps_release_draft(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            view=subprocess.CompletedProcess([],0,stdout='{"isDraft":true}')
            failure=subprocess.CalledProcessError(1,['gh','release','upload'])
            with patch.object(publish_release.subprocess,'run',side_effect=[view,failure]) as run:
                with self.assertRaises(subprocess.CalledProcessError):
                    publish_release.publish('owner/repo','v1.0.16',root)
                self.assertEqual(run.call_count,2)

    def test_untagged_draft_cannot_be_published(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            view=subprocess.CompletedProcess([],0,stdout='{"isDraft":true}')
            uploaded=subprocess.CompletedProcess([],0)
            missing_tag=subprocess.CalledProcessError(1,['gh','api'])
            with patch.object(publish_release.subprocess,'run',side_effect=[view,uploaded,missing_tag]) as run:
                with self.assertRaises(subprocess.CalledProcessError):
                    publish_release.publish('owner/repo','v1.0.16',root)
                self.assertEqual(run.call_count,3)

    def test_draft_cannot_publish_unverified_existing_assets(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            view=subprocess.CompletedProcess([],0,stdout='{"isDraft":true,"assets":[{"name":"old-unsigned.zip"}]}')
            with patch.object(publish_release.subprocess,'run',return_value=view) as run:
                with self.assertRaisesRegex(RuntimeError,'outside the verified delivery'):
                    publish_release.publish('owner/repo','v1.0.16',root)
                self.assertEqual(run.call_count,1)

    def test_new_prerelease_requires_a_pushed_tag(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=pathlib.Path(temporary);release_fixture(root)
            view=subprocess.CompletedProcess([],1,stdout='')
            with patch.object(publish_release.subprocess,'run',return_value=view) as run:
                publish_release.publish('owner/repo','v1.0.16-rc.1',root)
            self.assertIn('--verify-tag',run.call_args.args[0]);self.assertIn('--prerelease',run.call_args.args[0])


    def test_hashing_does_not_require_python_311(self):
        with tempfile.TemporaryDirectory() as temporary:
            path=pathlib.Path(temporary)/'binary';path.write_bytes(b'release-payload')
            with patch.object(hashlib,'file_digest',None,create=True):
                self.assertEqual(portable_runtime.digest(path),hashlib.sha256(path.read_bytes()).hexdigest())

    def test_signing_error_does_not_disclose_tool_output(self):
        with patch.object(sign_payload.subprocess,'run',return_value=subprocess.CompletedProcess([],1,stdout=b'private-password',stderr=b'private-certificate')):
            with self.assertRaisesRegex(RuntimeError,'Release signing tool failed: codesign') as error:
                sign_payload.run('codesign','private-password')
            self.assertNotIn('private',str(error.exception))

    def test_notarization_requires_accepted_status(self):
        credentials={'APPLE_ID':'private','APPLE_TEAM_ID':'private','APPLE_APP_PASSWORD':'private'}
        with patch.dict(os.environ,credentials),patch.object(sys,'argv',['notarize','payload']),patch.object(notarize_payload.subprocess,'run',side_effect=[subprocess.CompletedProcess([],0),subprocess.CompletedProcess([],0,stdout=json.dumps({'status':'Invalid'}))]):
            with self.assertRaisesRegex(RuntimeError,'did not accept'):
                notarize_payload.main()

    def test_notarization_accepts_valid_response(self):
        credentials={'APPLE_ID':'private','APPLE_TEAM_ID':'private','APPLE_APP_PASSWORD':'private'}
        with patch.dict(os.environ,credentials),patch.object(sys,'argv',['notarize','payload']),patch.object(notarize_payload.subprocess,'run',side_effect=[subprocess.CompletedProcess([],0),subprocess.CompletedProcess([],0,stdout=json.dumps({'status':'Accepted','id':'fixture'}))]):
            notarize_payload.main()

if __name__=='__main__':unittest.main()
