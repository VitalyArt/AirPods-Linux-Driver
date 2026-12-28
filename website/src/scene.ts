import * as T from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";

export async function mount(el: HTMLElement) {
    const renderer = new T.WebGLRenderer({ antialias: true, alpha: true });
    const scene = new T.Scene();
    const { scene: model } = await new GLTFLoader().loadAsync(
        import.meta.env.BASE_URL + "pods.glb",
    );
    const env = new RoomEnvironment(),
        pm = new T.PMREMGenerator(renderer);
    scene.environment = pm.fromScene(env, 0.035).texture;
    env.dispose();
    pm.dispose();
    scene.environmentIntensity = 0.09;
    const camera = new T.OrthographicCamera(-3.25, 3.25, 2.8, -2.8, 0.1, 40);
    camera.position.z = 12;
    scene.add(model);
    const pair = model.children.slice();
    pair.forEach((bud) => {
        const center = new T.Box3()
            .setFromObject(bud)
            .getCenter(new T.Vector3());
        bud.children.forEach((part) => part.position.sub(center));
        bud.rotation.order = "ZXY";
    });
    const key = new T.DirectionalLight(0xfffaff, 2.1);
    key.position.set(-3, 5, 3);
    const rim = new T.DirectionalLight(0xb9acff, 2);
    rim.position.set(2, -4, -3);
    scene.add(key, rim, new T.HemisphereLight(0xffffff, 0x9892bc, 0.8));
    let x = 0,
        y = 0,
        drag = 0,
        start = 0,
        frame = 0,
        visible = true;
    function draw() {
        frame = 0;
        if (!visible) return;
        const p = Math.min(1, scrollY / innerHeight);
        pair.forEach((bud, i) => {
            const s = i ? -1 : 1;
            bud.position.set(s * (1.5 + p * 0.42), s * 0.54, 0);
            bud.rotation.set(
                i ? 0.23 : 0.22,
                s * (i ? 0.38 : 3.55) + x * 0.23 + drag + s * p * 3.8,
                s * (i ? -0.54 : 0.45) + y * 0.12,
            );
        });
        key.position.x = -3 + x;
        renderer.render(scene, camera);
    }
    function update() {
        if (!frame) frame = requestAnimationFrame(draw);
    }
    function resize() {
        renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
        renderer.setSize(el.clientWidth, el.clientHeight, false);
        draw();
    }
    const canvas = renderer.domElement;
    el.append(canvas);
    resize();
    el.classList.add("ready");
    canvas.addEventListener("webglcontextlost", () =>
        el.classList.remove("ready"),
    );
    new ResizeObserver(resize).observe(el);
    new IntersectionObserver(([e]) => {
        visible = e.isIntersecting;
        update();
    }).observe(el);
    addEventListener("scroll", update, { passive: true });
    canvas.onpointerdown = (e) => {
        start = e.clientX - drag * 90;
        canvas.setPointerCapture(e.pointerId);
    };
    canvas.onpointermove = (e) => {
        if (canvas.hasPointerCapture(e.pointerId))
            drag = (e.clientX - start) / 90;
        else {
            x = (e.offsetX / el.clientWidth) * 2 - 1;
            y = (e.offsetY / el.clientHeight) * 2 - 1;
        }
        update();
    };
}
