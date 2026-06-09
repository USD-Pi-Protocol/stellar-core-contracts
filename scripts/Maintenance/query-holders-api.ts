import http from "http";

http.get("http://localhost:8080/v1/holders", (res) => {
    let data = "";
    res.on("data", (chunk) => {
        data += chunk;
    });
    res.on("end", () => {
        console.log("=== Holders API Response ===");
        try {
            console.log(JSON.stringify(JSON.parse(data), null, 2));
        } catch {
            console.log(data);
        }
    });
}).on("error", (err) => {
    console.error("API error:", err.message);
});
