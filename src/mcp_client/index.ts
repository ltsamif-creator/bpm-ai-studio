/**
 * MCP-клиент для BPM AI Studio.
 * Подключается к локальному MCP-серверу (Streamable HTTP, localhost:3100).
 */

const MCP_BASE_URL = import.meta.env?.VITE_MCP_URL || 'http://127.0.0.1:3100';
const MCP_ENDPOINT = `${MCP_BASE_URL}/mcp`;

let requestId = 0;

export interface MCPTool {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
}

export interface MCPToolResult {
  success: boolean;
  data?: unknown;
  error?: { code: number; message: string; data?: unknown };
}

class MCPClient {
  private async call(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
    requestId += 1;
    const payload = {
      jsonrpc: '2.0',
      id: requestId,
      method,
      params,
    };

    const response = await fetch(MCP_ENDPOINT, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(payload),
    });

    if (!response.ok) {
      throw new Error(`MCP HTTP error: ${response.status} ${response.statusText}`);
    }

    const json = await response.json();

    if (json.error) {
      throw new Error(`MCP error ${json.error.code}: ${json.error.message}`);
    }

    return json.result;
  }

  async listTools(): Promise<MCPTool[]> {
    const result: any = await this.call('tools/list', {});
    return result.tools || [];
  }

  async callTool(toolName: string, toolArgs: Record<string, unknown>): Promise<MCPToolResult> {
    try {
      const result: any = await this.call('tools/call', {
        name: toolName,
        arguments: toolArgs,
      });
      return { success: true, data: result };
    } catch (error: any) {
      return {
        success: false,
        error: {
          code: -32603,
          message: error.message || 'Unknown MCP error',
        },
      };
    }
  }

  async healthCheck(): Promise<boolean> {
    try {
      const response = await fetch(`${MCP_BASE_URL}/health`, { method: 'GET' });
      return response.ok;
    } catch {
      return false;
    }
  }
}

export const mcpClient = new MCPClient();
