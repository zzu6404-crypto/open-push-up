// Entry point: installs the browser bridge, loads styles and starts the Rust/WASM app.
import './styles.css';
import './main';
import init from './pkg/opu_web.js';

init().catch((err) => {
  console.error('[opu] init failed', err);
});
