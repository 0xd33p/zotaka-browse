import json
import sys
import unittest
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import config
from fixture_server import FixtureServer


class FixtureServerTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = FixtureServer().start()

    @classmethod
    def tearDownClass(cls):
        cls.server.stop()

    def fetch(self, path: str):
        with urllib.request.urlopen(self.server.url(path), timeout=5) as response:
            return response.status, dict(response.headers), response.read()

    def test_all_fixtures_are_served(self):
        for fixture in config.FIXTURES:
            status, headers, body = self.fetch(fixture["path"])
            self.assertEqual(status, 200)
            self.assertIn("text/html", headers["Content-Type"])
            self.assertEqual(headers["Cache-Control"], "no-store")
            self.assertIn(b"<!DOCTYPE html>", body)

    def test_article_and_dom_fixture_sizes(self):
        _, _, article = self.fetch("/article.html")
        self.assertIn(b"Section 12", article)
        _, _, dom = self.fetch("/dom5000.html")
        self.assertEqual(dom.count(b'class="node"'), 5000)

    def test_spa_assets_are_served_as_json_and_javascript(self):
        status, headers, body = self.fetch("/spa-data.json")
        self.assertEqual(status, 200)
        self.assertIn("application/json", headers["Content-Type"])
        payload = json.loads(body)
        self.assertEqual(len(payload["items"]), 20)
        status, headers, body = self.fetch("/spa-app.js")
        self.assertEqual(status, 200)
        self.assertIn("javascript", headers["Content-Type"])
        self.assertIn(b"benchReady", body)

    def test_missing_and_traversal_return_404(self):
        for path in ("/missing.html", "/../Cargo.toml", "/%2e%2e/Cargo.toml"):
            with self.assertRaises(urllib.error.HTTPError) as context:
                self.fetch(path)
            self.assertEqual(context.exception.code, 404)


if __name__ == "__main__":
    unittest.main()
