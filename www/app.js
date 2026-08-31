// Fission AI — Sovereign Microkernel Engine
// Web frontend: loads WASM, drives the render loop, updates stats.

import init, { WebRenderer } from './pkg/valoric_web.js';

const state = {
    renderer: null,
    currentScene: 'grid',
    statsInterval: null,
};

// --- WebGPU Support Detection ---
async function detectWebGPU() {
    // Check if navigator.gpu exists
    if (!navigator.gpu) {
        return {
            supported: false,
            reason: 'no_gpu_object',
            message: 'navigator.gpu is not available in this browser.',
        };
    }

    // Try to get an adapter
    let adapter;
    try {
        adapter = await navigator.gpu.requestAdapter();
    } catch (err) {
        return {
            supported: false,
            reason: 'request_failed',
            message: `WebGPU adapter request failed: ${err.message}`,
        };
    }

    if (!adapter) {
        return {
            supported: false,
            reason: 'no_adapter',
            message: 'No GPU adapter found. WebGPU may be disabled or your GPU/driver is not supported.',
        };
    }

    // Try to get a device — this is the real test
    try {
        const device = await adapter.requestDevice();
        if (!device) {
            return {
                supported: false,
                reason: 'no_device',
                message: 'Adapter found but device creation failed. Your GPU may not support WebGPU.',
            };
        }
        device.destroy(); // Clean up test device
        return { supported: true, adapter };
    } catch (err) {
        return {
            supported: false,
            reason: 'device_failed',
            message: `Device creation failed: ${err.message}`,
        };
    }
}

// --- Beautiful Error Popup ---
function showWebGPUError(details) {
    const overlay = document.getElementById('loading-overlay');
    overlay.classList.remove('hidden');

    const isChrome = /Chrome/.test(navigator.userAgent) && !/Edge/.test(navigator.userAgent);
    const isEdge = /Edge/.test(navigator.userAgent) || /Edg/.test(navigator.userAgent);
    const isFirefox = /Firefox/.test(navigator.userAgent);
    const isSafari = /Safari/.test(navigator.userAgent) && !/Chrome/.test(navigator.userAgent);

    let browserSpecific = '';
    if (isChrome) {
        browserSpecific = `
            <div class="popup-instruction">
                <strong>To enable WebGPU in Chrome:</strong>
                <ol>
                    <li>Go to <code>chrome://flags/#enable-unsafe-webgpu</code></li>
                    <li>Set <strong>WebGPU</strong> to <strong>Enabled</strong></li>
                    <li>Restart Chrome</li>
                    <li>Reload this page</li>
                </ol>
            </div>
        `;
    } else if (isEdge) {
        browserSpecific = `
            <div class="popup-instruction">
                <strong>To enable WebGPU in Edge:</strong>
                <ol>
                    <li>Go to <code>edge://flags/#enable-unsafe-webgpu</code></li>
                    <li>Set <strong>WebGPU</strong> to <strong>Enabled</strong></li>
                    <li>Restart Edge</li>
                    <li>Reload this page</li>
                </ol>
            </div>
        `;
    } else if (isFirefox) {
        browserSpecific = `
            <div class="popup-instruction">
                <strong>Firefox:</strong> WebGPU is not yet enabled by default in Firefox.
                Please use Chrome 113+ or Edge 113+ for the best experience.
            </div>
        `;
    } else if (isSafari) {
        browserSpecific = `
            <div class="popup-instruction">
                <strong>Safari:</strong> WebGPU requires Safari 18+ or Technology Preview.
                Please use Chrome 113+ or Edge 113+ for the best experience.
            </div>
        `;
    } else {
        browserSpecific = `
            <div class="popup-instruction">
                Please use <strong>Chrome 113+</strong> or <strong>Edge 113+</strong> with WebGPU enabled.
            </div>
        `;
    }

    overlay.innerHTML = `
        <div class="popup-container">
            <div class="popup-header">
                <div class="popup-icon">⚡</div>
                <h2 class="popup-title">WebGPU Not Available</h2>
            </div>
            <p class="popup-message">
                This demo requires WebGPU — the modern GPU API for the web.
                Your browser either doesn't support it or it's not enabled yet.
            </p>
            ${browserSpecific}
            <div class="popup-error-details">
                <code>${details.message}</code>
            </div>
            <div class="popup-actions">
                <button class="btn btn-primary" onclick="location.reload()">
                    ↻ Reload Page
                </button>
                <a href="https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API" 
                   target="_blank" class="btn btn-ghost">
                    Learn More ↗
                </a>
            </div>
            <p class="popup-note">
                Running in a VM, remote desktop, or headless environment?
                WebGPU requires direct GPU access. Try on a local machine with a dedicated GPU.
            </p>
            <p class="popup-note">
                Don't have WebGPU? The native binary runs on any machine with a GPU:
                <code>cargo run --release -p valoric-render</code>
            </p>
        </div>
    `;
}

// --- Main Entry ---
async function main() {
    // First: check WebGPU support BEFORE loading WASM
    const webgpu = await detectWebGPU();

    if (!webgpu.supported) {
        console.warn('[Fission] WebGPU not available:', webgpu.message);
        showWebGPUError(webgpu);
        return;
    }

    console.log('[Fission] WebGPU adapter found, initializing...');

    try {
        // Initialize the WASM module
        await init();

        // Set up the launch button
        const launchBtn = document.getElementById('btn-launch');
        launchBtn.addEventListener('click', () => launchDemo());

        // Set up scene buttons
        document.querySelectorAll('.scene-btn[data-scene]').forEach(btn => {
            btn.addEventListener('click', () => {
                const scene = btn.dataset.scene;
                loadScene(scene);
                updateActiveScene(btn);
            });
        });

        // Reset view button
        document.getElementById('btn-reset').addEventListener('click', () => {
            if (state.renderer) {
                state.renderer.reset_camera();
            }
        });

        // Auto-launch after a brief delay (for the loading animation)
        setTimeout(() => launchDemo(), 800);

    } catch (err) {
        console.error('Failed to initialize:', err);
        showInitError(err.message || String(err));
    }
}

async function launchDemo() {
    const overlay = document.getElementById('loading-overlay');
    const canvas = document.getElementById('render-canvas');

    try {
        // Size the canvas to its container
        const container = document.getElementById('canvas-container');
        canvas.width = container.clientWidth * window.devicePixelRatio;
        canvas.height = container.clientHeight * window.devicePixelRatio;

        // Create the renderer
        state.renderer = await new WebRenderer(canvas);

        // Hide loading overlay
        overlay.classList.add('hidden');

        // Start stats update loop
        startStatsLoop();

        console.log(`[Fission] Renderer initialized: ${state.renderer.node_count()} nodes`);

    } catch (err) {
        console.error('Failed to launch demo:', err);
        showInitError(err.message || String(err));
    }
}

function loadScene(name) {
    if (!state.renderer) return;
    try {
        state.renderer.load_scene(name);
        state.currentScene = name;
        console.log(`[Fission] Loaded scene: ${name} (${state.renderer.node_count()} nodes)`);
    } catch (err) {
        console.error('Failed to load scene:', err);
    }
}

function updateActiveScene(activeBtn) {
    document.querySelectorAll('.scene-btn[data-scene]').forEach(btn => {
        btn.classList.toggle('active', btn === activeBtn);
    });
}

function startStatsLoop() {
    const nodesEl = document.getElementById('stat-nodes');
    const fpsEl = document.getElementById('stat-fps');
    const frameEl = document.getElementById('stat-frame');
    const zoomEl = document.getElementById('stat-zoom');

    state.statsInterval = setInterval(() => {
        if (!state.renderer) return;

        const nodes = state.renderer.node_count();
        const fps = state.renderer.fps();
        const frameTime = state.renderer.frame_time_ms();
        const zoom = state.renderer.zoom();

        nodesEl.textContent = nodes.toLocaleString();
        fpsEl.textContent = fps > 0 ? fps.toFixed(0) : '—';
        frameEl.textContent = frameTime > 0 ? frameTime.toFixed(1) + 'ms' : '—';
        zoomEl.textContent = zoom.toFixed(2) + '×';

        // Color-code FPS
        if (fps >= 120) fpsEl.style.color = '#5c7cff';
        else if (fps >= 60) fpsEl.style.color = '#52c41a';
        else if (fps >= 30) fpsEl.style.color = '#faad14';
        else fpsEl.style.color = '#ff5c5c';

    }, 100);
}

function showInitError(msg) {
    const overlay = document.getElementById('loading-overlay');
    overlay.classList.remove('hidden');
    overlay.innerHTML = `
        <div class="popup-container">
            <div class="popup-header">
                <div class="popup-icon">⚠️</div>
                <h2 class="popup-title">Initialization Failed</h2>
            </div>
            <p class="popup-message">The renderer could not start.</p>
            <div class="popup-error-details">
                <code>${msg}</code>
            </div>
            <div class="popup-actions">
                <button class="btn btn-primary" onclick="location.reload()">
                    ↻ Try Again
                </button>
            </div>
        </div>
    `;
}

// Handle window resize
window.addEventListener('resize', () => {
    if (!state.renderer) return;
    const canvas = document.getElementById('render-canvas');
    const container = document.getElementById('canvas-container');
    canvas.width = container.clientWidth * window.devicePixelRatio;
    canvas.height = container.clientHeight * window.devicePixelRatio;
});

// Start
main();
