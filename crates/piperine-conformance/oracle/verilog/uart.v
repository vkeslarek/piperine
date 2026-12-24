// The twin of `UartTx` (section E.4 of the specification): a transmitter paced by a tick every fourth clock, sending 0x53, then 0xA6 asked for while the
// first is still on the line, so that it is accepted at the first edge in the idle state.
// Kept from showing: the enum `Tx` has no Verilog type, so the state is a tag and a count and only the ports are compared; every register has an initial
// value; the inputs change at the falling edge, never with the edge that reads them.
`timescale 1ns/1ns
module uart(input wire clk, input wire baud_tick, input wire start, input wire [7:0] data, output reg txd, output wire busy);
    localparam [1:0] IDLE = 2'd0, START = 2'd1, DATA = 2'd2, STOP = 2'd3;
    reg [1:0] st = IDLE;
    reg [2:0] n = 3'd0;
    reg [7:0] sh = 8'd0;
    assign busy = st != IDLE;
    initial txd = 1'b1;
    always @(posedge clk) begin
        if (st == IDLE) begin
            if (start) begin
                sh <= data;
                st <= START;
            end
        end else if (baud_tick) begin
            case (st)
                START: begin txd <= 1'b0; st <= DATA; n <= 3'd0; end
                DATA: begin
                    txd <= sh[0];
                    sh <= sh >> 1;
                    if (n == 3'd7) st <= STOP;
                    else n <= n + 3'd1;
                end
                default: begin txd <= 1'b1; st <= IDLE; end
            endcase
        end
    end
endmodule

module testbench;
    reg clk = 1'b0;
    reg tick = 1'b0;
    reg start = 1'b0;
    reg [7:0] data = 8'h53;
    reg [7:0] edges = 8'd0;
    wire txd;
    wire busy;
    uart dut(.clk(clk), .baud_tick(tick), .start(start), .data(data), .txd(txd), .busy(busy));

    always #5 clk = !clk;

    always @(negedge clk) begin
        edges <= edges + 8'd1;
        tick <= edges[1:0] == 2'd3;
        if (edges == 8'd2) start <= 1'b1;
        if (edges == 8'd3) start <= 1'b0;
        if (edges == 8'd20) begin start <= 1'b1; data <= 8'hA6; end
        if (edges == 8'd60) start <= 1'b0;
    end

    always_comb $display("clk %0d %b", $time, clk);
    always_comb $display("tick %0d %b", $time, tick);
    always_comb $display("start %0d %b", $time, start);
    always_comb $display("data %0d %b", $time, data);
    always_comb $display("txd %0d %b", $time, txd);
    always_comb $display("busy %0d %b", $time, busy);

    initial #1002 $finish;
endmodule
