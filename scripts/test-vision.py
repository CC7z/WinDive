"""BörüAI visual control integration test. Use a disposable desktop and empty inbox."""

import argparse
import pathlib
import re
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("log", type=pathlib.Path)
parser.add_argument("inbox", type=pathlib.Path)
parser.add_argument(
    "--window",
    action="store_true",
    help="Use the isolated F6-fixture.txt Notepad window",
)
parser.add_argument(
    "--camera", action="store_true", help="Run the model on a synthetic canvas stream"
)
args = parser.parse_args()
assert args.inbox.is_dir() and not any(args.inbox.iterdir()), "Use an empty test inbox"
url = re.search(r"http://127\.0\.0\.1:[0-9]+/hud#[a-zA-Z0-9_-]+", args.log.read_text())[
    0
]
base = url.split("/hud")[0]
artifacts = pathlib.Path("artifacts/f6")
artifacts.mkdir(parents=True, exist_ok=True)
with sync_playwright() as p:
    b = p.chromium.launch(
        executable_path="/usr/bin/chromium",
        headless=True,
        args=["--disable-dev-shm-usage", "--enable-unsafe-swiftshader"],
    )
    page = b.new_page(viewport={"width": 1330, "height": 830})
    page.set_default_timeout(10000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(url)

    def pin():
        page.locator("#pin").get_by_text(re.compile("[0-9]{4}")).wait_for()
        return page.inner_text("#pin").replace(" ", "")

    if args.camera:
        cam = b.new_page(
            viewport={"width": 414, "height": 736}, has_touch=True, is_mobile=True
        )
        cam.on("pageerror", lambda e: errors.append(str(e)))
        cam.add_init_script(path="tests/vision/hand.js")
        cam.goto(base + "/kamera")
        cam.fill("#code", pin())
        cam.click("form button")
        cam.click("#start", timeout=5000)
        page.get_by_text("Kamera açık", exact=True).wait_for(timeout=25000)
        cam.get_by_text("El algılandı", exact=True).wait_for(timeout=15000)
        page.get_by_text("El algılandı", exact=True).wait_for(timeout=10000)
        page.screenshot(path=artifacts / "tracking.png", full_page=True)
        print("Model / synthetic stream:", cam.inner_text("#label"))
        cam.screenshot(path=artifacts / "camera.png", full_page=True)
        cam.click("#start")
        cam.click("#exit")
        cam.wait_for_selector("#code")
        cam.close()

    def post(route, data, token="", expected=200):
        headers = {"origin": base, "Authorization": "Bearer " + token}
        response = page.request.post(base + route, headers=headers, data=data)
        assert response.status == expected, (route, response.status, expected)
        if expected == 200:
            return response.json()

    code = pin()
    camera = post("/visual/camera", {"op": "pair", "code": code})["token"]
    post("/visual/camera", {"op": "pair", "code": code}, expected=423)
    post("/visual/desktop", {"op": "status"}, camera, 401)
    post("/event", {"seq": 1, "action": {"op": "stop"}}, camera, 401)
    post(
        "/visual/camera", {"op": "frame", "seq": 1, "hand": [[10, 0]] * 21}, camera, 400
    )
    hand = [
        [0.48, 0.85],
        [0.39, 0.73],
        [0.27, 0.65],
        [0.2, 0.56],
        [0.12, 0.45],
        [0.33, 0.49],
        [0.31, 0.36],
        [0.29, 0.25],
        [0.27, 0.15],
        [0.45, 0.45],
        [0.45, 0.31],
        [0.45, 0.19],
        [0.45, 0.08],
        [0.57, 0.47],
        [0.58, 0.34],
        [0.59, 0.22],
        [0.60, 0.14],
        [0.66, 0.53],
        [0.70, 0.43],
        [0.73, 0.35],
        [0.76, 0.27],
    ]
    seq = 0

    def frame(points):
        global seq
        seq += 1
        return post(
            "/visual/camera", {"op": "frame", "seq": seq, "hand": points}, camera
        )

    def swipe(dx, dy):
        for i in range(7):
            t = max(0, min(1, (i - 2) / 3))
            h = [[x + t * dx, y + t * dy] for x, y in hand]
            gap = 0.12 if i in [0, 1, 6] else 0.02
            h[4] = [0.42 + t * dx - gap, 0.45 + t * dy]
            h[8] = [0.42 + t * dx + gap, 0.45 + t * dy]
            result=frame(h)
            if i==4:
                assert result["pinch"], (result,page.inner_text("#events"))
            page.wait_for_timeout(95)
        page.wait_for_timeout(780)

    frame(hand)
    post("/visual/camera", {"op": "frame", "seq": seq, "hand": hand}, camera, 409)
    page.get_by_text("El algılandı", exact=True).wait_for()
    swipe(0.2, 0)
    page.get_by_text("Sağ · Deneme", exact=True).wait_for()
    assert not any(args.inbox.iterdir())
    for i in (1, 2):
        (args.inbox / f"Boru-{i:016d}.txt").write_text("örnek " + str(i))
    page.click("#files")
    frame(hand)
    page.click("#arm")
    page.wait_for_selector("#stop")
    swipe(0.2, 0)
    assert page.inner_text("#target").startswith("2 / 2"), page.inner_text("#events")
    chosen = page.inner_text("#target").split(" · ")[1]
    swipe(0, -0.23)
    assert (args.inbox / "Koleksiyon" / chosen).read_bytes() == (
        args.inbox / chosen
    ).read_bytes()
    frame(hand)
    page.wait_for_timeout(250)
    page.screenshot(path=artifacts / "hud.png", full_page=True)
    page.keyboard.press("Escape")
    page.wait_for_selector("#arm")
    if args.window:
        page.click("#window")
        page.click("#refresh")
        window = page.locator("#windows option").filter(has_text="F6-fixture.txt")
        window.wait_for(state="attached")
        page.select_option("#windows", value=window.get_attribute("value"))
        frame(hand)
        page.click("#arm")
        page.wait_for_selector("#stop")
        swipe(-0.2, 0)
        print(page.inner_text("#events"))
        page.get_by_text("Sol yarıya taşındı", exact=True).wait_for()
        swipe(0.2, 0)
        page.get_by_text("Sağ yarıya taşındı", exact=True).wait_for()
        page.keyboard.press("Escape")
        page.wait_for_selector("#arm")
        page.click("#files")
    frame(hand)
    page.click("#arm")
    page.wait_for_selector("#stop")
    page.wait_for_selector("#arm", timeout=5000)
    assert not page.is_enabled("#arm")
    page.click("#revoke")
    pin()
    post("/visual/camera", {"op": "frame", "seq": seq + 1, "hand": hand}, camera, 401)
    assert not errors, errors
    print(
        "PASS scoped token, replay, preview, file selection/copy, disarm, timeout, revoke"
    )
    b.close()
