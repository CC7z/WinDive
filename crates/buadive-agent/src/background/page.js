step => {
    if (!/^https?:$/.test(location.protocol) || document.readyState === 'loading') return null;
    if (step.op === 'title') return document.title || location.hostname;
    const el = document.querySelector(step.selector);
    if (!el || el.matches(':disabled')) return null;
    switch (step.op) {
        case 'read':
            return (el.innerText || el.textContent || '').trim().slice(0, 4000) || null;
        case 'fill':
            if (!(el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement &&
                  ['text','search','email','tel','url'].includes(el.type)) || el.readOnly) {
                throw new Error('Not an editable text field');
            }
            Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value').set.call(el, step.value);
            el.dispatchEvent(new Event('input', {bubbles:true}));
            el.dispatchEvent(new Event('change', {bubbles:true}));
            return '';
        case 'click':
            if (!el.getClientRects().length) return null;
            if (el.matches('input[type=file],input[type=password]')) throw new Error('Unsupported input');
            el.click();
            return '';
    }
}
