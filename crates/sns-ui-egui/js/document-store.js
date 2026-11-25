// The only persistence boundary for the browser workbench.
const DATABASE = "sinesi-workbench";
let database;
let documentLease;
let previousLease;
let writes = Promise.resolve();

function inOrder(work) {
    const next = writes.then(work);
    writes = next.catch(() => {});
    return next;
}

function openDatabase() {
    if (!database) {
        database = new Promise((resolve, reject) => {
            const request = globalThis.indexedDB.open(DATABASE, 1);
            request.onupgradeneeded = () => {
                request.result.createObjectStore("projects");
                request.result.createObjectStore("session");
            };
            request.onsuccess = () => {
                request.result.onversionchange = () => {
                    request.result.close();
                    database = undefined;
                };
                resolve(request.result);
            };
            request.onerror = () => reject(request.error);
            request.onblocked = () => reject(new Error("Database update blocked"));
        }).catch(error => {
            database = undefined;
            throw error;
        });
    }
    return database;
}

export async function claimDocument(id) {
    if (documentLease?.id === id) return;
    if (!navigator.locks) throw new Error("browser.storage_unavailable");
    await new Promise((resolve, reject) => {
        navigator.locks.request("sinesi-project:" + id, { ifAvailable: true }, async lock => {
            if (!lock) {
                reject(new Error("browser.project_owned"));
                return;
            }
            previousLease = documentLease;
            previousLease?.release();
            await new Promise(release => {
                documentLease = { id, release, token: crypto.randomUUID() };
                resolve();
            });
        }).catch(reject);
    });
}

export function storeDocument(id, bytes) {
    return inOrder(async () => {
        await claimDocument(id);
        const db = await openDatabase();
        return new Promise((resolve, reject) => {
            const transaction = db.transaction(["projects", "session"], "readwrite");
            const session = transaction.objectStore("session");
            const project = transaction.objectStore("projects").put(bytes, id);
            const active = session.put(id, "active");
            const draft = session.get("draft");
            draft.onsuccess = () => {
                if (draft.result?.id === id) session.delete("draft");
            };
            transaction.oncomplete = () => resolve();
            transaction.onabort = () => reject(transaction.error ?? project.error ?? active.error);
            transaction.onerror = () => reject(transaction.error ?? project.error ?? active.error);
        });
    });
}

function sessionTransaction(db, mode, apply) {
    return new Promise((resolve, reject) => {
        const transaction = db.transaction("session", mode);
        const request = apply(transaction.objectStore("session"));
        transaction.oncomplete = () => resolve(request.result);
        transaction.onabort = () => reject(transaction.error);
        transaction.onerror = () => reject(transaction.error);
    });
}

export function storeDraft(id, bytes) {
    return inOrder(async () => {
        await claimDocument(id);
        const db = await openDatabase();
        const token = documentLease.token;
        await sessionTransaction(db, "readwrite", session => session.put({ id, bytes, token }, "draft"));
    });
}

export function forgetDraft(id) {
    const former = documentLease?.id === id ? documentLease : previousLease;
    if (former?.id !== id) return Promise.resolve();
    return inOrder(async () => {
        const db = await openDatabase();
        await sessionTransaction(db, "readwrite", session => {
            const draft = session.get("draft");
            draft.onsuccess = () => {
                if (draft.result?.id === id &&
                    (documentLease?.id === id || draft.result.token === former.token)) {
                    session.delete("draft");
                }
            };
            return draft;
        });
    });
}

export async function loadDraft() {
    const db = await openDatabase();
    return (await sessionTransaction(db, "readonly", session => session.get("draft")))?.bytes;
}

export async function loadDocument() {
    const db = await openDatabase();
    return new Promise((resolve, reject) => {
        const transaction = db.transaction(["projects", "session"], "readonly");
        const active = transaction.objectStore("session").get("active");
        let bytes;
        active.onsuccess = () => {
            if (typeof active.result !== "string") return;
            const stored = transaction.objectStore("projects").get(active.result);
            stored.onsuccess = () => { bytes = stored.result; };
        };
        transaction.oncomplete = () => {
            if (active.result && !bytes) {
                reject(new Error("browser.saved_project_missing"));
                return;
            }
            resolve(bytes);
        };
        transaction.onerror = () => reject(transaction.error);
        transaction.onabort = () => reject(transaction.error);
    });
}
