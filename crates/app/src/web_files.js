// Files from the computer for the Files panel (files_panel.rs, through web.rs): each
// comes as [path, Uint8Array], a folder as [path, null], paths relative to what was
// dropped or picked ("Folder/sub/file.txt").

/** What a drop brings: its files, and its folders with everything in them. The entries
 * are taken while the drop event lasts (they're gone afterwards), then read. */
export function readDrop(dataTransfer) {
  const entries = [];
  for (const item of dataTransfer.items ?? []) {
    if (item.kind !== 'file') continue;
    const entry = item.webkitGetAsEntry?.();
    const file = entry ? null : item.getAsFile();
    if (entry || file) entries.push(entry ?? file);
  }
  return (async () => {
    const out = [];
    for (const e of entries) await walk(e, '', out);
    return out;
  })();
}

async function walk(entry, prefix, out) {
  if (entry instanceof File) {
    out.push([entry.name, new Uint8Array(await entry.arrayBuffer())]);
    return;
  }
  const path = prefix + entry.name;
  if (entry.isFile) {
    const file = await new Promise((ok, fail) => entry.file(ok, fail));
    out.push([path, new Uint8Array(await file.arrayBuffer())]);
  } else if (entry.isDirectory) {
    out.push([path, null]);
    const reader = entry.createReader();
    // readEntries hands them out in batches, until an empty one.
    for (;;) {
      const batch = await new Promise((ok, fail) => reader.readEntries(ok, fail));
      if (batch.length === 0) break;
      for (const child of batch) await walk(child, path + '/', out);
    }
  }
}

/** Files (or a folder, with everything in it) picked in the browser's file chooser;
 * none when it's cancelled. */
export function pickFiles(folder) {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    if (folder) input.webkitdirectory = true;
    input.addEventListener('cancel', () => resolve([]));
    input.addEventListener('change', async () => {
      try {
        const out = [];
        for (const file of input.files ?? []) {
          const path = file.webkitRelativePath || file.name;
          out.push([path, new Uint8Array(await file.arrayBuffer())]);
        }
        resolve(out);
      } catch (e) {
        reject(e);
      }
    });
    input.click();
  });
}
