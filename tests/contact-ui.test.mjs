import assert from "node:assert/strict";
import test from "node:test";
import {
  createContactSubmitHandler,
  facebookMessengerHref,
  renderContactChannels,
} from "../public/contact-ui.mjs";

class TestElement {
  constructor(tagName = "div") {
    this.tagName = tagName;
    this.children = [];
    this.attributes = {};
    this.dataset = {};
    this.disabled = false;
    this.className = "";
    this.textContent = "";
    this.resetCount = 0;
  }

  append(child) {
    this.children.push(child);
  }

  setAttribute(name, value) {
    this.attributes[name] = value;
  }

  get childElementCount() {
    return this.children.length;
  }

  querySelector() {
    return this.submitButton;
  }

  reset() {
    this.resetCount += 1;
  }
}

const fakeDocument = {
  createElement: (tagName) => new TestElement(tagName),
};

function makeForm() {
  const form = new TestElement("form");
  form.submitButton = new TestElement("button");
  return form;
}

function formData() {
  const values = new Map([
    ["name", ""],
    ["contact_method", "phone"],
    ["contact_value", "+14155550123"],
    ["message", "Yêu cầu thử nghiệm"],
    ["consent", "on"],
  ]);
  return { get: (name) => values.get(name) };
}

function submitEvent() {
  return { preventDefault() {} };
}

test("channels without real values render as unavailable, non-clickable items", () => {
  const links = renderContactChannels({}, fakeDocument);
  assert.equal(links.children.length, 5);
  assert.ok(links.children.every((item) => item.tagName === "span"));
  assert.ok(links.children.every((item) => item.attributes["aria-disabled"] === "true"));

  const examples = renderContactChannels({
    phone: "SO_DIEN_THOAI_QUOC_TE_CUA_BAN",
    zalo: "SO_DIEN_THOAI_QUOC_TE_CUA_BAN",
    facebook_messenger: "TEN TAI KHOAN MESSENGER CUA BAN",
    whatsapp: "SO_DIEN_THOAI_QUOC_TE_CUA_BAN",
    viber: "SO_DIEN_THOAI_QUOC_TE_CUA_BAN",
  }, fakeDocument);
  assert.ok(examples.children.every((item) => item.tagName === "span"));
});

test("configured direct channels produce safe links", () => {
  const links = renderContactChannels({
    phone: "+14155550123",
    zalo: "0000000",
    facebook_messenger: "https://facebook.com/example.page",
    whatsapp: "+14155550123",
    viber: "+14155550123",
  }, fakeDocument);

  assert.deepEqual(links.children.map((item) => item.href), [
    "tel:+14155550123",
    "https://zalo.me/0000000",
    "https://m.me/example.page",
    "https://wa.me/14155550123",
    "viber://chat?number=%2B14155550123",
  ]);
});

test("Facebook URLs already stored in property data become valid Messenger links", () => {
  assert.equal(
    facebookMessengerHref("https://facebook.com/example.page"),
    "https://m.me/example.page",
  );
  assert.equal(facebookMessengerHref("javascript:alert(1)"), null);
});

test("form exposes sending, success and error states and ignores duplicate submits", async () => {
  const form = makeForm();
  const formMessage = new TestElement("p");
  let resolveRequest;
  let requestCount = 0;
  let submittedPayload;
  const handler = createContactSubmitHandler({
    form,
    formMessage,
    getPropertyId: () => "sample-property",
    readFormData: formData,
    request: (payload) => {
      requestCount += 1;
      submittedPayload = payload;
      return new Promise((resolve) => {
        resolveRequest = resolve;
      });
    },
  });

  const pending = handler(submitEvent());
  assert.equal(formMessage.dataset.state, "sending");
  assert.equal(form.submitButton.disabled, true);
  await handler(submitEvent());
  assert.equal(requestCount, 1);
  assert.deepEqual(submittedPayload, {
    property_id: "sample-property",
    name: null,
    contact_method: "phone",
    contact_value: "+14155550123",
    message: "Yêu cầu thử nghiệm",
    consent: true,
  });

  resolveRequest({
    ok: true,
    json: async () => ({ message: "Đã gửi yêu cầu liên lạc." }),
  });
  await pending;
  assert.equal(formMessage.dataset.state, "success");
  assert.equal(form.submitButton.disabled, false);
  assert.equal(form.resetCount, 1);
});

test("API and network failures show an error state and retain form contents", async () => {
  const form = makeForm();
  const formMessage = new TestElement("p");
  const apiError = createContactSubmitHandler({
    form,
    formMessage,
    getPropertyId: () => null,
    readFormData: formData,
    request: async () => ({
      ok: false,
      json: async () => ({ message: "Bạn đã gửi quá nhiều yêu cầu liên lạc." }),
    }),
  });

  await apiError(submitEvent());
  assert.equal(formMessage.dataset.state, "error");
  assert.match(formMessage.textContent, /quá nhiều yêu cầu liên lạc/);
  assert.equal(form.resetCount, 0);

  const networkError = createContactSubmitHandler({
    form,
    formMessage,
    getPropertyId: () => null,
    readFormData: formData,
    request: async () => {
      throw new Error("offline");
    },
  });
  await networkError(submitEvent());
  assert.equal(formMessage.dataset.state, "error");
  assert.match(formMessage.textContent, /Chưa có xác nhận/);
});
