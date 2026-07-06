// 👁️ AI Vision System

const { BrowserWindow } = require('electron');

/**
 * Initialize AI Vision module
 */
function initialize() {
    console.log('[AI Vision] Initialized');
}

/**
 * Capture the current screen content
 * @returns {Promise<string|null>} Base64 encoded image data or null
 */
async function captureScreen() {
    const windows = BrowserWindow.getAllWindows();
    if (windows.length === 0) return null;

    const mainWindow = windows[0];

    try {
        const image = await mainWindow.capturePage();
        return image.toDataURL();
    } catch (error) {
        console.error("[AI Vision] Capture Error:", error);
        return null;
    }
}

module.exports = {
    initialize,
    captureScreen
};
