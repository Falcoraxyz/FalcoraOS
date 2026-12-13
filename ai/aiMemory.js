// 🧠 AI Memory System

const fs = require('fs');
const path = require('path');
const { app } = require('electron');

// Memory file location
const memoryPath = path.join(path.dirname(__dirname), 'memory.json');

/**
 * Load all memories from storage
 * @returns {Array} Array of memory objects
 */
function loadMemory() {
    try {
        if (!fs.existsSync(memoryPath)) return [];
        return JSON.parse(fs.readFileSync(memoryPath, 'utf8'));
    } catch (error) {
        console.error("[AI Memory] Load Error:", error);
        return [];
    }
}

/**
 * Save memories to storage
 * @param {Array} data - Array of memory objects
 */
function saveMemory(data) {
    try {
        fs.writeFileSync(memoryPath, JSON.stringify(data, null, 2));
    } catch (error) {
        console.error("[AI Memory] Save Error:", error);
    }
}

/**
 * Add a new memory entry
 * @param {string} text - Memory content
 * @returns {string} Confirmation message
 */
function addMemory(text) {
    const memories = loadMemory();
    memories.push({
        id: Date.now().toString(),
        content: text,
        timestamp: Date.now()
    });
    saveMemory(memories);
    return "Memory stored.";
}

/**
 * Remove a memory by ID
 * @param {string} id - Memory ID to remove
 * @returns {string} Confirmation message
 */
function removeMemory(id) {
    let memories = loadMemory();
    memories = memories.filter(m => m.id !== id);
    saveMemory(memories);
    return "Memory deleted.";
}

/**
 * Clear all memories
 * @returns {string} Confirmation message
 */
function clearMemory() {
    saveMemory([]);
    return "All memories cleared.";
}

module.exports = {
    loadMemory,
    saveMemory,
    addMemory,
    removeMemory,
    clearMemory
};
