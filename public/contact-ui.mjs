const directChannels = [
  ["phone", "Điện thoại"],
  ["zalo", "Zalo"],
  ["facebook_messenger", "Facebook Messenger"],
  ["whatsapp", "WhatsApp"],
  ["viber", "Viber"],
];

function phoneDigits(value) {
  const trimmed = value.trim();
  if (!/^\+?[0-9][0-9\s()-]*$/.test(trimmed)) return null;
  const digits = trimmed.replace(/\D/g, "");
  return digits.length >= 7 && digits.length <= 15 ? digits : null;
}

function internationalDigits(value) {
  const digits = phoneDigits(value);
  return digits && !digits.startsWith("0") ? digits : null;
}

function channelHref(key, value) {
  if (typeof value !== "string" || !value.trim()) return null;

  if (key === "phone") {
    const trimmed = value.trim();
    const digits = phoneDigits(trimmed);
    if (!digits) return null;
    return `tel:${trimmed.startsWith("+") ? "+" : ""}${digits}`;
  }

  if (key === "zalo") {
    const digits = phoneDigits(value);
    return digits ? `https://zalo.me/${digits}` : null;
  }

  if (key === "whatsapp" || key === "viber") {
    const digits = internationalDigits(value);
    if (!digits) return null;
    if (key === "whatsapp") return `https://wa.me/${digits}`;
    return `viber://chat?number=${encodeURIComponent(`+${digits}`)}`;
  }

  if (key === "facebook_messenger") {
    return facebookMessengerHref(value);
  }

  return null;
}

export function facebookMessengerHref(value) {
  if (typeof value !== "string" || !value.trim()) return null;
  const account = value.trim();
  if (/^[A-Za-z0-9._-]{1,100}$/.test(account)) {
    return `https://m.me/${encodeURIComponent(account)}`;
  }

  let url;
  try {
    url = new URL(account);
  } catch {
    return null;
  }
  if (
    url.protocol !== "https:"
    || !["facebook.com", "www.facebook.com", "m.me"].includes(url.hostname.toLowerCase())
  ) {
    return null;
  }

  const username = url.pathname.split("/").filter(Boolean)[0];
  if (!username || !/^[A-Za-z0-9._-]{1,100}$/.test(username)) return null;
  return `https://m.me/${encodeURIComponent(username)}`;
}

export function renderContactChannels(config, documentRef) {
  const links = documentRef.createElement("div");
  links.className = "seller-contacts direct-contact-channel-list";
  for (const [key, label] of directChannels) {
    const href = channelHref(key, config?.[key]);
    if (!href) {
      const unavailable = documentRef.createElement("span");
      unavailable.className = "seller-contact-link is-unconfigured";
      unavailable.setAttribute("aria-disabled", "true");
      unavailable.textContent = `${label} (chưa cấu hình)`;
      links.append(unavailable);
      continue;
    }

    const link = documentRef.createElement("a");
    link.className = "seller-contact-link";
    link.textContent = label;
    link.href = href;
    if (href.startsWith("https:")) {
      link.target = "_blank";
      link.rel = "noopener noreferrer";
    }
    links.append(link);
  }
  return links;
}

export function createContactSubmitHandler({
  form,
  formMessage,
  request,
  getPropertyId,
  readFormData = (element) => new FormData(element),
}) {
  let submitting = false;
  const submitButton = form.querySelector('button[type="submit"]');

  return async (event) => {
    event.preventDefault();
    if (submitting) return;

    submitting = true;
    submitButton.disabled = true;
    formMessage.dataset.state = "sending";
    formMessage.textContent = "Đang gửi yêu cầu liên lạc...";

    try {
      const formData = readFormData(form);
      const response = await request({
        property_id: getPropertyId(),
        name: formData.get("name") || null,
        contact_method: formData.get("contact_method"),
        contact_value: formData.get("contact_value"),
        message: formData.get("message"),
        consent: formData.get("consent") === "on",
      });

      let result;
      try {
        result = await response.json();
      } catch {
        formMessage.dataset.state = "error";
        formMessage.textContent = "Chưa nhận được xác nhận rằng yêu cầu đã được lưu.";
        return;
      }

      if (!response.ok) {
        formMessage.dataset.state = "error";
        formMessage.textContent = result.message || "Chưa thể gửi yêu cầu liên lạc.";
        return;
      }

      formMessage.dataset.state = "success";
      formMessage.textContent = result.message || "Đã gửi yêu cầu liên lạc.";
      form.reset();
    } catch {
      formMessage.dataset.state = "error";
      formMessage.textContent = "Không kết nối được. Chưa có xác nhận rằng yêu cầu đã được lưu.";
    } finally {
      submitting = false;
      submitButton.disabled = false;
    }
  };
}
