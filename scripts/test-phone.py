"""Exercise a disposable Linux desktop on loopback with two mobile clients."""

import re, pathlib, subprocess, sys, time
from playwright.sync_api import sync_playwright

log = pathlib.Path(sys.argv[1])
pin = re.findall(r"5 dakika\): (\d{8})", log.read_text())[-1]
url = "http://127.0.0.1:17923"
with sync_playwright() as p:
    browser = p.chromium.launch(
        executable_path="/usr/bin/chromium",
        headless=True,
        args=[
            "--disable-dev-shm-usage",
            "--use-fake-device-for-media-stream",
            "--use-fake-ui-for-media-stream",
            "--use-file-for-fake-audio-capture="
            + str(pathlib.Path("tests/voice-tr/math2.wav").resolve())
            + "%noloop",
        ],
    )
    page = browser.new_page(
        viewport={"width": 384, "height": 832}, has_touch=True, is_mobile=True
    )
    page.set_default_timeout(6500)
    page.on("pageerror", lambda err: print("page error", err))
    page.on("response", lambda r: print(r.request.method, r.status, r.url))
    page.goto(url)
    assert (
        page.request.post(
            url + "/event",
            headers={"origin": url},
            data={"seq": 1, "action": {"op": "notepad"}},
        ).status
        == 401
    )
    assert (
        page.request.post(
            url + "/pair",
            headers={"origin": "https://invalid.example"},
            data={"code": pin},
        ).status
        == 403
    )
    page.fill("#pin", pin)
    page.check("#remember")
    page.click("form button")
    page.wait_for_selector("#panel")
    assert (
        page.request.post(
            url + "/pair", headers={"origin": url}, data={"code": pin}
        ).status
        == 403
    )
    deck = browser.new_page(viewport={"width": 740, "height": 360})
    deck.goto(url + "/#panel")
    deck.fill("#pin", re.findall(r"5 dakika\): (\d{8})", log.read_text())[-1])
    deck.click("form button")
    deck.wait_for_selector("#panel")
    assert not deck.is_visible("#pad")
    assert (
        page.request.post(
            url + "/pair", headers={"origin": url}, data={"code": pin}
        ).status
        == 423
    )
    deck.screenshot(path="artifacts/f5/deck.png", full_page=True)
    page.screenshot(path="artifacts/f5/panel.png", full_page=True)
    box = page.locator("#pad").bounding_box()
    x, y = box["x"] + 45, box["y"] + 60
    page.mouse.move(x, y)
    page.mouse.down()
    with page.expect_response("**/event") as r:
        page.mouse.move(x + 35, y + 10)
    assert r.value.ok
    page.mouse.up()
    page.click("#airTab")
    assert page.locator("#airTab").get_attribute("aria-pressed") == "true"
    page.mouse.move(x, y)
    page.mouse.down()
    with page.expect_response("**/event") as r:
        page.evaluate(
            """() => {for (const alpha of [359,1]) dispatchEvent(new DeviceOrientationEvent('deviceorientation',{alpha,beta:55}))}"""
        )
    assert r.value.ok
    page.mouse.up()
    page.click("#padTab")
    for op in ("stop", "notepad"):
        with deck.expect_response("**/event") as r:
            deck.click('[data-op="' + op + '"]')
        assert r.value.ok
    time.sleep(1)
    windows = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
    print(
        "windows",
        [s for s in windows.splitlines() if "BörüAI" in s or "mousepad" in s.lower()][:4],
    )
    assert "mousepad" in windows.lower()
    deck.click("#disconnect")
    deck.wait_for_selector("#login")
    page.set_input_files("#file", "artifacts/f5/panel.png")
    page.locator("#swipe").evaluate("e=>e.scrollIntoView({block:'center'})")
    box = page.locator("#swipe").bounding_box()
    x, y = box["x"] + 85, box["y"] + 60
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x, y - 80)
    with page.expect_response("**/photo") as r:
        page.mouse.up()
    assert r.value.ok
    page.get_by_text(re.compile("Kaydedildi .*png")).wait_for()
    name = page.inner_text("#msg").split(" · ")[-1]
    assert re.fullmatch(r"Boru-[a-zA-Z0-9_-]+\.png", name)
    assert (
        (pathlib.Path("artifacts/f5/photos") / name).read_bytes().startswith(b"\x89PNG")
    )
    page.set_input_files(
        "#file",
        {"name": "örnek.txt", "mimeType": "text/plain", "buffer": "BörüAI".encode()},
    )
    with page.expect_response("**/photo") as r:
        page.click("#upload")
    page.get_by_text(re.compile("Kaydedildi .*txt")).wait_for()
    assert (
        pathlib.Path("artifacts/f5/photos") / page.inner_text("#msg").split(" · ")[-1]
    ).read_text() == "BörüAI"
    page.reload()
    page.wait_for_selector("#panel")
    if "--test-voice" in sys.argv:
        page.click("#record")
        page.get_by_text("Bitir ve tanı", exact=False).wait_for()
        page.wait_for_timeout(3150)
        with page.expect_response("**/voice", timeout=65000) as r:
            page.click("#record")
        page.wait_for_timeout(350)
        print(r.value.status, page.inner_text("#msg"))
        assert r.value.ok and "→ 36" in page.inner_text("#msg")
    page.click("#disconnect")
    page.wait_for_selector("#login")
    browser.close()
    print("PASS")
